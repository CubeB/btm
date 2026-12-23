local HOLD_KEY = ({[0] = 88, 67, 86})[Client.setting(1)]
local SHIFT, ESCAPE, PAGE_UP, PAGE_DOWN = 16, 27, 33, 34
local BUILD = 14
local MAX_SPACING, MAX_ORDERS, MAX_SITES, TEST_BATCH = 16, 200, 2048, 256
local RETEST_TICKS = 8
-- The colours of the game's own placement box.
local VALID, INVALID = 233, 213
local TEXT, SHADOW = 255, 0

local mapW, mapH, sea = Map.size()
local spacing = Client.setting(2)
local figure
local swallowed = false
-- The build type to leave when Shift goes up: the presentation does that only after a click of its own.
local leaving

local function placing(st)
  return st.mode == BUILD and st.buildType ~= 0
end

local function inView(st, x, y)
  return x >= st.viewX and x < st.viewX + st.viewW and y >= st.viewY and y < st.viewY + st.viewH
end

local function clamp(v, low, high)
  return math.max(low, math.min(v, high))
end

-- The interface's own search for the ground under the pointer (specs/presentation-battle.md, 4.E.8).
local function project(st, sx, sy)
  local x = clamp(st.scrollX + sx - st.viewX, 0, 16 * mapW - 1)
  local y = clamp(st.scrollZ + sy - st.viewY, 0, 16 * mapH - 1)
  local function row(z)
    return z - math.max(Map.height(x, clamp(z, 0, 16 * mapH - 1)), sea) // 2
  end
  local base = y // 16 * 16
  local z = base + 128
  while z > base and row(z) > y do z = z - 16 end
  local s1, s2 = row(z), row(z + 16)
  if s1 < y and y <= s2 then z = z + (y - s1) * 16 // (s2 - s1) end
  return x, z
end

-- The state is older than the frame's events, so its ground point is an event's only when the pointer hasn't moved since.
local function groundAt(st, sx, sy)
  if st.covered or (st.pointerX == sx and st.pointerY == sy) then return st.x, st.z end
  return project(st, sx, sy)
end

local function cellAt(f, x, z)
  return (x - 8 * f.fx + 8) // 16, (z - 8 * f.fz + 8) // 16
end

-- In the build mode the interface gives no unit under the pointer, so the building is found by its footprint.
local function buildingAt(x, z)
  local units = View.units({"type", "x", "z"})
  for i = 1, units.n do
    local def = UnitDefs[units.type[i]]
    if not def.mobile then
      local w, h = def.footprintX, def.footprintZ
      local left, top = units.x[i] - 8 * w, units.z[i] - 8 * h
      if x >= left and x < left + 16 * w and z >= top and z < top + 16 * h then
        return {x = (left + 8) // 16, z = (top + 8) // 16, w = w, h = h}
      end
    end
  end
end

local function lineSites(f, rows, add)
  local dx, dz = f.endX - f.startX, f.endZ - f.startZ
  local stepX, stepZ = f.fx + spacing, f.fz + spacing
  local nx, nz = math.abs(dx) // stepX, math.abs(dz) // stepZ
  if dx < 0 then stepX = -stepX end
  if dz < 0 then stepZ = -stepZ end
  local alongX = math.abs(dx) >= math.abs(dz)
  local long, across = nx, nz
  if not alongX then long, across = nz, nx end
  if not rows then across = 0 end
  for j = 0, across do
    for i = 0, long do
      local a = j % 2 == 0 and i or long - i
      local cx, cz = a, j
      if not alongX then cx, cz = j, a end
      if not add(f.startX + cx * stepX, f.startZ + cz * stepZ) then return end
    end
  end
end

-- Each side runs from its own corner of the rectangle to the far end of the next side's sites, so the four never overlap,
-- whatever the sizes. A length the sites don't divide is left as gaps shared out along the side.
local function ringSites(f, add)
  local b = f.ring
  local x0, z0 = b.x - spacing, b.z - spacing
  local w, h = b.w + 2 * spacing, b.h + 2 * spacing
  local sites = {}
  local function side(length, size, place)
    local n = length // size
    for i = 0, n do
      local gap = n > 0 and i * (length % size) // n or 0
      sites[#sites + 1] = {place(i * size + gap)}
    end
  end
  side(w, f.fx, function(d) return x0 + d, z0 - f.fz end)
  side(h, f.fz, function(d) return x0 + w, z0 + d end)
  side(w, f.fx, function(d) return x0 + w - f.fx - d, z0 + h end)
  side(h, f.fz, function(d) return x0 - f.fx, z0 + h - f.fz - d end)
  local first, least = 1, math.huge
  for i, s in ipairs(sites) do
    local dx, dz = 16 * s[1] + 8 * f.fx - f.pressX, 16 * s[2] + 8 * f.fz - f.pressZ
    local d = dx * dx + dz * dz
    if d < least then first, least = i, d end
  end
  for i = 0, #sites - 1 do
    local s = sites[(first - 1 + i) % #sites + 1]
    add(s[1], s[2])
  end
end

local function layOut(f, rows)
  local flat = {}
  local function add(cx, cz)
    if cx >= 0 and cz >= 0 and cx + f.fx <= mapW and cz + f.fz <= mapH then
      flat[#flat + 1] = cx
      flat[#flat + 1] = cz
    end
    return #flat < 2 * MAX_SITES
  end
  if f.ring then ringSites(f, add) else lineSites(f, rows, add) end
  return flat
end

local function refresh(f, rows, force)
  local shape = table.concat({f.startX or 0, f.startZ or 0, f.endX or 0, f.endZ or 0, spacing, rows and 1 or 0}, " ")
  local tick = Client.tick()
  if not force and f.shape == shape and tick < f.tested + RETEST_TICKS then return end
  f.shape, f.tested = shape, tick
  local flat, sites, valid = layOut(f, rows), {}, 0
  for from = 1, #flat, 2 * TEST_BATCH do
    local batch = table.move(flat, from, math.min(from + 2 * TEST_BATCH - 1, #flat), 1, {})
    local ok, heights = Site.test(f.type, batch)
    for i = 1, #batch // 2 do
      sites[#sites + 1] = {batch[2 * i - 1], batch[2 * i], ok[i], heights[i]}
      if ok[i] then valid = valid + 1 end
      if valid == MAX_ORDERS then break end
    end
    if valid == MAX_ORDERS then break end
  end
  f.sites, f.valid = sites, valid
end

-- The end moves with the pointer from the start, which the snap mod may have put beside the pointer.
local function moveEnd(f, x, z)
  if f.ring or not x then return end
  local cx, cz = cellAt(f, x, z)
  f.endX, f.endZ = f.startX + cx - f.pressCellX, f.startZ + cz - f.pressCellZ
end

local function begin(st, e)
  local x, z = groundAt(st, e.x, e.y)
  if not x then return false end
  local def = UnitDefs[st.buildType]
  local f = {type = st.buildType, fx = def.footprintX, fz = def.footprintZ, pressX = x, pressZ = z}
  f.ring = buildingAt(x, z)
  if not f.ring then
    f.pressCellX, f.pressCellZ = cellAt(f, x, z)
    f.startX, f.startZ = f.pressCellX, f.pressCellZ
    if st.pointerX == e.x and st.pointerY == e.y then
      f.startX, f.startZ = st.siteX or f.startX, st.siteZ or f.startZ
    else
      f.settle = {e.x, e.y}
    end
    f.endX, f.endZ = f.startX, f.startZ
  end
  figure = f
  return true
end

local function place(st, e)
  local f = figure
  figure = nil
  if not placing(st) or st.buildType ~= f.type or st.dialog then return end
  if inView(st, e.x, e.y) then moveEnd(f, groundAt(st, e.x, e.y)) end
  refresh(f, e.ctrl, true)
  local sent = 0
  for _, s in ipairs(f.sites) do
    if s[3] then
      if not Order.build(nil, f.type, s[1], s[2], e.shift or sent > 0) then break end
      sent = sent + 1
    end
  end
  if sent == 0 then return end
  if e.shift then leaving = f.type else UI.mode(1) end
end

Client.on("input", function(e)
  if e.type == "keyup" then
    if e.key == HOLD_KEY then swallowed = false end
  elseif e.type == "keydown" then
    if e.key == HOLD_KEY then
      swallowed = (e.repeated and swallowed) or placing(UI.state())
      return swallowed
    elseif e.key == PAGE_UP or e.key == PAGE_DOWN then
      if not placing(UI.state()) or not (figure or Client.held(HOLD_KEY)) then return end
      spacing = clamp(spacing + (e.key == PAGE_UP and 1 or -1), 0, MAX_SPACING)
      return true
    elseif e.key == ESCAPE and figure then
      figure = nil
      return true
    end
  elseif e.type == "down" then
    if e.button == 1 then
      local st = UI.state()
      return placing(st) and Client.held(HOLD_KEY) and inView(st, e.x, e.y) and begin(st, e)
    elseif e.button == 2 and figure then
      figure = nil
      return true
    end
  elseif e.type == "up" and e.button == 1 and figure then
    place(UI.state(), e)
  end
end)

Client.on("frame", function()
  if not figure and not leaving then return end
  local st = UI.state()
  if figure and (not placing(st) or st.buildType ~= figure.type or st.dialog or #UI.selection() == 0) then figure = nil end
  if leaving then
    if not placing(st) or st.buildType ~= leaving then
      leaving = nil
    elseif not figure and not Client.held(SHIFT) then
      leaving = nil
      UI.mode(1)
    end
  end
end)

-- The game's own preview stands on the figure's last site instead of beside the figure.
Client.on("site", function(t)
  local last = figure and figure.type == t.type and figure.sites and figure.sites[#figure.sites]
  if last then return last[1], last[2] end
end)

Client.on("draw", function()
  local f = figure
  if not f then return end
  local st = UI.state()
  if f.settle then
    if st.siteX and st.pointerX == f.settle[1] and st.pointerY == f.settle[2] then f.startX, f.startZ = st.siteX, st.siteZ end
    f.settle = nil
  end
  if inView(st, st.pointerX, st.pointerY) then moveEnd(f, st.x, st.z) end
  refresh(f, st.ctrl)
  for _, s in ipairs(f.sites) do
    local color = s[3] and VALID or INVALID
    if st.covered then
      Draw.site(f.type, s[1], s[2], color)
    else
      -- Draw.site is at the ground's height, so under water it is beside the placement box, which has the site's own.
      local x, y = UI.toScreen(16 * s[1], s[4], 16 * s[2])
      Draw.rect(x, y, x + 16 * f.fx + 1, y + 16 * f.fz + 1, color)
    end
  end
end)

Client.on("drawscreen", function()
  if not figure and not Client.held(HOLD_KEY) then return end
  local st = UI.state()
  if not placing(st) or st.dialog or st.typing or not inView(st, st.pointerX, st.pointerY) then return end
  local text = "Spacing " .. spacing
  if figure and figure.sites then text = figure.valid .. " to build, spacing " .. spacing end
  local x, y = st.pointerX + 16, st.pointerY + 16
  if x + 160 > st.viewX + st.viewW then x = st.pointerX - 160 end
  if y + 20 > st.viewY + st.viewH then y = st.pointerY - 28 end
  Draw.text(x + 1, y + 1, text, SHADOW)
  Draw.text(x, y, text, TEXT)
end)
