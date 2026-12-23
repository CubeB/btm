-- What the megamap shows: the rows of the player's view, read once a tick, and their drawing.

local fit, icons = Megamap.fit, Megamap.icons

local picture = {}
Megamap.picture = picture

local WHITE = 255
local RADAR, SONAR, JAMMER, WEAPON = 233, 32, 211, 194
local GOOD, BAD, WAYPOINT, BUILD = 233, 211, 85, 194
local FEATURE, FEATURE_UNSEEN, VENT = 84, 89, 208

local FOG, RINGS = Client.setting(3) == 1, Client.setting(4) == 1
local FOG_TICKS, FEATURE_TICKS = 4, 30
local ORDER_LINES = 4000

local UNITS = {"id", "type", "owner", "x", "y", "z", "own", "allied", "selectable", "building"}
local CONTACTS = {"id", "owner", "x", "y", "z"}
local PROJECTILES = {"weapon", "x", "y", "z"}
local FEATURES = {"type", "x", "y", "z", "seen"}
local ORDERS = {"type", "target", "x", "y", "z"}

local units, contacts
local unitX, unitY, contactX, contactY = {}, {}, {}, {}
local shots = {xs = {}, ys = {}, colours = {}, n = 0}
local outlines = {}
local nukes = {xs = {}, ys = {}, n = 0}
local features = {}
local selection, chosen = {}, {}
local rows
local readAt, shotsAt, featuresAt, fogAt
local ground

local function add(list, x, y, colour)
  local n = list.n + 1
  list.n = n
  list.xs[n], list.ys[n], list.colours[n] = x, y, colour
end

local function cut(list)
  for k = #list.xs, list.n + 1, -1 do list.xs[k], list.ys[k], list.colours[k] = nil, nil, nil end
end

local function sameList(a, b)
  if #a ~= #b then return false end
  for i = 1, #a do
    if a[i] ~= b[i] then return false end
  end
  return true
end

local function readFeatures()
  features = {}
  local rows = View.features(FEATURES)
  for i = 1, rows.n do
    local def = FeatureDefs[rows.type[i]]
    if def and def.indestructible then
      local size = math.max(2, math.min(fit.length(16 * math.max(def.footprintX, def.footprintZ)), fit.block))
      local list = features[size]
      if not list then
        list = {xs = {}, ys = {}, colours = {}, n = 0}
        features[size] = list
      end
      local colour = FEATURE_UNSEEN
      if not FOG or rows.seen[i] then colour = def.geothermal and VENT or FEATURE end
      local x, y = fit.toScreen(rows.x[i], rows.y[i], rows.z[i])
      add(list, x, y, colour)
    end
  end
end

-- Shots and features are read as they are drawn: a callback of its own has instructions of its own.
local function readShots()
  shots.n, nukes.n = 0, 0
  local rows = View.projectiles(PROJECTILES)
  for i = 1, rows.n do
    local x, y = fit.toScreen(rows.x[i], rows.y[i], rows.z[i])
    local def = WeaponDefs[rows.weapon[i]]
    local icon = def and (def.targetable or def.interceptor) and icons.nuke()
    if icon then
      nukes.n = nukes.n + 1
      nukes.xs[nukes.n], nukes.ys[nukes.n] = x - icon.left, y - icon.top
    else
      add(shots, x, y, WHITE)
    end
  end
  cut(shots)
  for k = #nukes.xs, nukes.n + 1, -1 do nukes.xs[k], nukes.ys[k] = nil, nil end
end

function picture.forget()
  readAt, shotsAt, featuresAt = nil, nil, nil
end

-- Reads the units when the tick or the selection has changed since the last read.
function picture.read()
  local tick, now = Client.tick(), UI.selection()
  local same = sameList(now, selection)
  if same and tick == readAt then return end
  if not same then
    selection, chosen = now, {}
    for i = 1, #now do chosen[now[i]] = true end
  end
  if tick ~= readAt then
    units, contacts, rows = View.units(UNITS), View.contacts(CONTACTS), nil
  end
  readAt = tick

  icons.clear()
  for _, list in pairs(outlines) do list.n = 0 end
  local ofContact, ofUnit, colourOf = icons.ofContact, icons.ofUnit, icons.colourOf
  local fx, fy, fw, fh, ww, wh = fit.x, fit.y, fit.w, fit.h, fit.worldW, fit.worldH
  local xs, ys, zs, owners = contacts.x, contacts.y, contacts.z, contacts.owner
  for i = 1, contacts.n do
    local x, y = fx + xs[i] * fw // ww, fy + (zs[i] - ys[i] // 2) * fh // wh
    contactX[i], contactY[i] = x, y
    local g = ofContact(owners[i])
    local n = g.n + 1
    g.n = n
    g.xs[n], g.ys[n] = x - g.left, y - g.top
    if g.colours then g.colours[n] = colourOf(owners[i]) end
  end
  local ids, types = units.id, units.type
  xs, ys, zs, owners = units.x, units.y, units.z, units.owner
  for i = 1, units.n do
    local x, y = fx + xs[i] * fw // ww, fy + (zs[i] - ys[i] // 2) * fh // wh
    unitX[i], unitY[i] = x, y
    local owner, isChosen = owners[i], chosen[ids[i]]
    local g = ofUnit(types[i], owner, isChosen)
    if isChosen and g.size then
      local size = g.size + 2
      outlines[size] = outlines[size] or {xs = {}, ys = {}, colours = {}, n = 0}
      add(outlines[size], x, y, WHITE)
    end
    local n, colours = g.n + 1, g.colours
    g.n = n
    g.xs[n], g.ys[n] = x - g.left, y - g.top
    if colours then colours[n] = colourOf(owner) end
  end
  icons.trim()
  for _, list in pairs(outlines) do cut(list) end
end

-- The row whose icon is nearest to a screen point, among those it is on: a unit's number, and its row of the units when it is one.
function picture.pick(sx, sy)
  local found, row
  local least = math.maxinteger
  local types, owners = units.type, units.owner
  for i = 1, units.n do
    local dx, dy = unitX[i] - sx, unitY[i] - sy
    if dx > -32 and dx < 32 and dy > -32 and dy < 32 then
      local d = dx * dx + dy * dy
      local reach = math.max(icons.ofUnit(types[i], owners[i], chosen[units.id[i]]).reach, 4)
      if d <= reach * reach and d < least then found, row, least = units.id[i], i, d end
    end
  end
  for i = 1, contacts.n do
    local dx, dy = contactX[i] - sx, contactY[i] - sy
    if dx > -32 and dx < 32 and dy > -32 and dy < 32 then
      local d = dx * dx + dy * dy
      local reach = math.max(icons.ofContact(contacts.owner[i]).reach, 4)
      if d <= reach * reach and d < least then found, row, least = contacts.id[i], -i, d end
    end
  end
  if row and row < 0 then return found, nil, -row end
  return found, row
end

-- The selected units that can move.
function picture.movers()
  local list = {}
  for i = 1, units.n do
    local def = chosen[units.id[i]] and UnitDefs[units.type[i]]
    if def and def.mobile then list[#list + 1] = units.id[i] end
  end
  return list
end

function picture.isMine(row)
  return row and units.selectable[row] and units.own[row]
end

function picture.inBox(x0, y0, x1, y1)
  local list = {}
  for i = 1, units.n do
    local x, y = unitX[i], unitY[i]
    if x >= x0 and x <= x1 and y >= y0 and y <= y1 and picture.isMine(i) then list[#list + 1] = units.id[i] end
  end
  return list
end

function picture.sameType(row)
  local list, kind = {}, units.type[row]
  for i = 1, units.n do
    if units.type[i] == kind and picture.isMine(i) then list[#list + 1] = units.id[i] end
  end
  return list
end

local function rowOf(id)
  if not rows then
    rows = {}
    for i = 1, units.n do rows[units.id[i]] = i end
    for i = 1, contacts.n do rows[contacts.id[i]] = -i end
  end
  return rows[id]
end

local function screenOf(id)
  local row = rowOf(id)
  if not row then return nil end
  if row > 0 then return unitX[row], unitY[row] end
  return contactX[-row], contactY[-row]
end

local function drawGround(tick, resized)
  if resized and ground then
    Image.free(ground)
    ground = nil
  end
  if not ground then
    ground = Image.map(fit.w, fit.h, FOG)
    fogAt = tick
  elseif FOG and (tick - fogAt >= FOG_TICKS or tick < fogAt) then
    Image.refresh(ground)
    fogAt = tick
  end
  if ground then Draw.image(ground, fit.x, fit.y) end
end

local function ring(x, y, range, colour)
  if range and range > 0 then Draw.circle(x, y, fit.length(range), colour) end
end

local function drawSelectedRings()
  for i = 1, #selection do
    local row = rowOf(selection[i])
    if row and row > 0 and not units.building[row] then
      local def = icons.typeInfo(units.type[row]).def
      local x, y = unitX[row], unitY[row]
      ring(x, y, def.radar, RADAR)
      ring(x, y, def.sonar, SONAR)
      ring(x, y, def.radarJammer, JAMMER)
      ring(x, y, def.sonarJammer, JAMMER)
    end
  end
end

local function drawWeaponRings(row)
  if not units.own[row] and not units.allied[row] then return end
  for _, weapon in ipairs(icons.typeInfo(units.type[row]).def.weapons or {}) do
    local def = WeaponDefs[weapon]
    if def then ring(unitX[row], unitY[row], def.range, WEAPON) end
  end
end

local function footprint(def, x, y, colour)
  local w = math.max(fit.length(16 * def.footprintX), 3)
  local h = math.max(fit.length(16 * def.footprintZ), 3)
  Draw.rect(x - w // 2, y - h // 2, x - w // 2 + w, y - h // 2 + h, colour)
end

-- A line to a target ends where the player sees the target; an order whose target is out of the view has no line, so that
-- none tells where it went.
local function drawOrders()
  local left = ORDER_LINES
  for i = 1, #selection do
    local x, y = screenOf(selection[i])
    if x then
      local orders = View.orders(selection[i], ORDERS)
      left = left - orders.n
      if left < 0 then return end
      local xs, ys, zs = orders.x, orders.y, orders.z
      for k = 1, orders.n do
        local target, toX, toY = orders.target[k], nil, nil
        if target and target >= 0 then toX, toY = screenOf(target) end
        if not toX and (not target or target <= 0) and (xs[k] ~= 0 or zs[k] ~= 0) then
          toX, toY = fit.toScreen(xs[k], ys[k], zs[k])
        end
        if toX then
          local kind = orders.type[k]
          local def = kind and kind > 0 and icons.typeInfo(kind).def
          Draw.line(x, y, toX, toY, def and BUILD or WAYPOINT)
          if def and def.footprintX then footprint(def, toX, toY, BUILD) end
          x, y = toX, toY
        end
      end
    end
  end
end

local function drawSite(state)
  local def = UnitDefs[state.buildType]
  if not def or not state.siteX then return end
  local x, z = 16 * state.siteX + 8 * def.footprintX, 16 * state.siteZ + 8 * def.footprintZ
  local sx, sy = fit.toScreen(x, Map.height(x, z), z)
  footprint(def, sx, sy, state.siteValid and GOOD or BAD)
end

function picture.draw(state, pointer, box, resized)
  local tick = Client.tick()
  if tick ~= shotsAt then
    shotsAt = tick
    readShots()
  end
  if not featuresAt or tick - featuresAt >= FEATURE_TICKS then
    featuresAt = tick
    readFeatures()
  end
  Draw.clip(fit.x, fit.y, fit.x + fit.w, fit.y + fit.h)
  drawGround(tick, resized)
  for size, list in pairs(features) do Draw.dots(list.xs, list.ys, list.colours, size) end
  if shots.n > 0 then Draw.dots(shots.xs, shots.ys, shots.colours, 2) end
  if nukes.n > 0 then Draw.images(icons.nuke().image, nukes.xs, nukes.ys) end
  for size, list in pairs(outlines) do
    if list.n > 0 then Draw.dots(list.xs, list.ys, list.colours, size) end
  end
  icons.draw()

  local id, row, contact = picture.pick(pointer.x, pointer.y)
  if id then
    local x, y = unitX[row], unitY[row]
    if contact then x, y = contactX[contact], contactY[contact] end
    local owner = row and units.owner[row] or contacts.owner[contact]
    local drawn = icons.drawHover(row and units.type[row], owner, chosen[id] or false, x, y)
    if icons.circleHover or not drawn then Draw.circle(x, y, 6, WHITE) end
  end
  if RINGS then
    drawSelectedRings()
    if state.shift and row then drawWeaponRings(row) end
  end
  if state.shift then drawOrders() end
  if state.mode == 14 and pointer.place then drawSite(state) end

  local x0, y0 = fit.toScreen(state.scrollX, 0, state.scrollZ)
  local x1, y1 = fit.toScreen(state.scrollX + state.viewW, 0, state.scrollZ + state.viewH)
  Draw.rect(x0, y0, x1, y1, WHITE)
  Draw.clip()
  if box then Draw.rect(box[1], box[2], box[3] + 1, box[4] + 1, WHITE) end
end
