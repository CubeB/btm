local function on(n) return Client.setting(n) ~= 0 end
local SELECT_ARMED, IDLE_BUILDER, IDLE_FACTORY = on(1), on(2), on(3)
local DOUBLE_CLICK, DRAG_FILTER, HUNDRED = on(4), on(5), on(6)

local LEFT = 1
local DEFAULT_MODE = 1
local KEY_B, KEY_F, KEY_S, KEY_W, KEY_Y = 66, 70, 83, 87, 89

local CLICK_MS, CLICK_PIXELS = 400, 4
-- A box let go before this many ticks and smaller than this is a click to the game (specs/presentation-interface.md, 4.7).
local BOX_TICKS, BOX_PIXELS = 25, 32

local mobile, flying = {}, {}
local armed, builder, factory = {}, {}, {}

do
  local function hasWeapon(d)
    for _, w in ipairs(d.weapons) do
      if w > 0 then return true end
    end
    return false
  end
  local groups = {
    {of = armed, word = "CTRL_W", otherwise = hasWeapon},
    {of = builder, word = "CTRL_B", otherwise = function(d) return d.builder and d.mobile end},
    {of = factory, word = "CTRL_F", otherwise = function(d) return d.builder and not d.mobile end},
  }
  for _, g in ipairs(groups) do g.guess = {} end
  -- Type 0 is no unit's.
  local k = 1
  local d = UnitDefs[k]
  while d do
    mobile[k], flying[k] = d.mobile, d.flying
    for _, g in ipairs(groups) do
      if d.categories[g.word] then
        g.of[k], g.found = true, true
      elseif g.otherwise(d) then
        g.guess[k] = true
      end
    end
    k = k + 1
    d = UnitDefs[k]
  end
  for _, g in ipairs(groups) do
    if not g.found then
      for t in pairs(g.guess) do g.of[t] = true end
    end
  end
end

local function ownOnScreen(wanted)
  local s = UI.state()
  local u = View.units({"id", "type", "x", "y", "z", "own", "selectable"})
  local list = {}
  for i = 1, u.n do
    if u.own[i] and u.selectable[i] and wanted(u.type[i]) then
      local x, y = UI.toScreen(u.x[i], u.y[i], u.z[i])
      if x >= s.viewX and y >= s.viewY and x < s.viewX + s.viewW and y < s.viewY + s.viewH then
        list[#list + 1] = u.id[i]
      end
    end
  end
  return list
end

local function selectArmed()
  UI.select(ownOnScreen(function(t) return armed[t] and mobile[t] and not flying[t] end))
end

-- Order kinds of a unit that nobody gave work (specs/orders.md): none and the three Standby orders.
local STANDING = {[0] = true, [41] = true, [42] = true, [64] = true}
-- The same when nothing else is queued: a factory's rally points (QMove, QPatrol) and an idle aircraft's landing.
local STANDING_ALONE = {[30] = true, [31] = true, [52] = true}

local function idle(u, order)
  if STANDING[order] then return true end
  if not STANDING_ALONE[order] then return false end
  local o = View.orders(u, {"kind"})
  for i = 1, o.n do
    if not (STANDING[o.kind[i]] or STANDING_ALONE[o.kind[i]]) then return false end
  end
  return true
end

local function cycle(wanted)
  local last = 0
  return function()
    local u = View.units({"id", "type", "x", "y", "z", "own", "selectable", "building", "order"})
    local first, after
    for i = 1, u.n do
      local id = u.id[i]
      if u.own[i] and u.selectable[i] and not u.building[i] and wanted(u.type[i]) and idle(id, u.order[i]) then
        if not first or id < u.id[first] then first = i end
        if id > last and (not after or id < u.id[after]) then after = i end
      end
    end
    local i = after or first
    if not i then return end
    last = u.id[i]
    UI.select({last})
    UI.camera(u.x[i], u.z[i] - u.y[i] // 2)
  end
end

local ctrlKeys = {
  [KEY_S] = SELECT_ARMED and selectArmed or nil,
  [KEY_B] = IDLE_BUILDER and cycle(function(t) return builder[t] and mobile[t] end) or nil,
  [KEY_F] = IDLE_FACTORY and cycle(function(t) return factory[t] end) or nil,
}
local filters = DRAG_FILTER and {[KEY_W] = armed, [KEY_B] = builder, [KEY_Y] = factory} or {}

local frame = 0
local taken = {}    -- keys whose press was consumed, so that their repeats are too, even after Ctrl is let go
local lastClick     -- the last press that can start a double click
local boxPress      -- the press that starts the game's selection box, while the button is held
local pending       -- a filter waiting for the game to end the box

local function boxHeld()
  return boxPress and (boxPress.frame == frame or UI.state().box)
end

local function keyDown(e)
  if e.repeated and taken[e.key] then return true end
  taken[e.key] = nil
  local act = e.ctrl and ctrlKeys[e.key]
  if act then
    taken[e.key] = true
    if not e.repeated then act() end
    return true
  end
  if filters[e.key] and not e.ctrl and not e.alt and boxHeld() then
    taken[e.key] = true
    return true
  end
end

local function sameType(u, add)
  local units = View.units({"id", "type", "own", "selectable"})
  for i = 1, units.n do
    if units.id[i] == u then
      if not (units.own[i] and units.selectable[i]) then return false end
      local type = units.type[i]
      local list = add and UI.selection() or {}
      for _, id in ipairs(ownOnScreen(function(t) return t == type end)) do list[#list + 1] = id end
      UI.select(list)
      return true
    end
  end
  return false
end

local function leftDown(e)
  local s = UI.state()
  boxPress = nil
  local onView = e.x >= s.viewX and e.y >= s.viewY and e.x < s.viewX + s.viewW and e.y < s.viewY + s.viewH
  if s.covered or s.mode ~= DEFAULT_MODE or not onView then
    lastClick = nil
    return
  end
  local now, c = Client.time(), lastClick
  lastClick = {time = now, x = e.x, y = e.y}
  if DOUBLE_CLICK and c and s.hover and now - c.time <= CLICK_MS
    and math.abs(e.x - c.x) <= CLICK_PIXELS and math.abs(e.y - c.y) <= CLICK_PIXELS and sameType(s.hover, e.shift) then
    lastClick = nil
    return true
  end
  boxPress = {frame = frame, tick = Client.tick()}
end

local function leftUp(e)
  local press, box = boxPress, UI.state().box
  boxPress = nil
  if not (press and box) then return end
  if Client.tick() - press.tick < BOX_TICKS and box[3] < BOX_PIXELS and box[4] < BOX_PIXELS then return end
  local wanted = {}
  for key, group in pairs(filters) do
    if Client.held(key) then wanted[#wanted + 1] = group end
  end
  if #wanted > 0 then pending = {wanted = wanted, before = e.shift and UI.selection() or {}} end
end

Client.on("input", function(e)
  if e.type == "keydown" then return keyDown(e) end
  if e.type == "keyup" then
    taken[e.key] = nil
  elseif e.button == LEFT then
    if e.type == "down" then return leftDown(e) end
    leftUp(e)
  end
end)

-- The game ends the box after this mod's callbacks of the frame, so its selection is filtered in the next one. A unit that
-- isn't wanted is left as it was before the box, which with Shift may be selected.
local function filterBox(p)
  local u = View.units({"id", "type"})
  local wanted = {}
  for i = 1, u.n do
    for _, group in ipairs(p.wanted) do
      if group[u.type[i]] then wanted[u.id[i]] = true end
    end
  end
  local before, listed, list = {}, {}, {}
  for _, id in ipairs(p.before) do before[id] = true end
  local now = UI.selection()
  for _, id in ipairs(now) do
    if wanted[id] or before[id] then
      list[#list + 1] = id
      listed[id] = true
    end
  end
  local kept = #list
  for _, id in ipairs(p.before) do
    if not wanted[id] and not listed[id] then list[#list + 1] = id end
  end
  if kept ~= #now or #list ~= kept then UI.select(list) end
end

Client.on("frame", function()
  frame = frame + 1
  if pending and not UI.state().box then
    local p = pending
    pending = nil
    filterBox(p)
  end
end)

if HUNDRED then
  Client.on("count", function(t)
    if not t.ctrl or t.count == 0 then return end
    return t.count > 0 and 100 or -100
  end)
end
