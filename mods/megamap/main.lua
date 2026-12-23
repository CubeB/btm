-- Opening and closing the megamap, and what the mouse does on it.

local fit, picture = Megamap.fit, Megamap.picture

local KEYS = {[0] = 9, 192, 77}
local ESCAPE = 27
local LEFT, RIGHT = 1, 2
local DEFAULT, MOVE = 1, 2
local DOUBLE_MS, DOUBLE_PIXELS = 400, 4
local DRAG_PIXELS = 4

local KEY, WHEEL = KEYS[Client.setting(1)], Client.setting(2) == 1

local open, resized = false, false
local pointer = {x = 0, y = 0}
local press, lastPress, held

local function show(on)
  if on and UI.state().box then return end
  open = on
  press, lastPress, held = nil, nil, nil
  if not on then return UI.cover(false) end
  resized = fit.update(UI.state()) or resized
  picture.forget()
  UI.cover(true, fit.x, fit.y, fit.w, fit.h)
end

local function closeAt(x, y)
  local wx, wz = fit.toPicture(x, y)
  show(false)
  if wx then UI.camera(wx, wz) end
end

local function select(list, shift)
  if not shift then return UI.select(list) end
  local toggled, result = {}, {}
  for _, id in ipairs(list) do toggled[id] = true end
  for _, id in ipairs(UI.selection()) do
    if toggled[id] then toggled[id] = nil else result[#result + 1] = id end
  end
  for _, id in ipairs(list) do
    if toggled[id] then result[#result + 1] = id end
  end
  UI.select(result)
end

local function addToSelection(list, shift)
  local result, has = {}, {}
  for _, id in ipairs(shift and UI.selection() or {}) do result[#result + 1], has[id] = id, true end
  for _, id in ipairs(list) do
    if not has[id] then result[#result + 1] = id end
  end
  UI.select(result)
end

local function giveDefault(e)
  local x, y, z = fit.toGround(e.x, e.y)
  if not x or #UI.selection() == 0 then return end
  local unit = picture.pick(e.x, e.y)
  if unit then return Order.give(nil, DEFAULT, x, y, z, unit, e.shift) end
  -- The default order on a tree or a wreck is to reclaim it, which a pixel of the whole map is too coarse to mean. A factory has
  -- no default order on ground, but would take a move as its rally point.
  local movers = picture.movers()
  if #movers > 0 then Order.give(movers, MOVE, x, y, z, nil, e.shift) end
end

local function leftClick(e, state)
  if not fit.toPicture(e.x, e.y) then return end
  local id, row = picture.pick(e.x, e.y)
  if picture.isMine(row) then select({id}, e.shift)
  elseif state.rightClick then UI.select({})
  else giveDefault(e) end
end

local function boxOf(x, y)
  return {math.min(press.x, x), math.min(press.y, y), math.max(press.x, x), math.max(press.y, y)}
end

local function leftPress(e)
  local before = lastPress
  lastPress = {x = e.x, y = e.y, time = Client.time()}
  if before and lastPress.time - before.time <= DOUBLE_MS
    and math.abs(e.x - before.x) <= DOUBLE_PIXELS and math.abs(e.y - before.y) <= DOUBLE_PIXELS then
    local id, row = picture.pick(e.x, e.y)
    if picture.isMine(row) then
      lastPress = nil
      return addToSelection(picture.sameType(row), e.shift)
    elseif not id and fit.toPicture(e.x, e.y) then
      return closeAt(e.x, e.y)
    end
  end
  press = {x = e.x, y = e.y}
end

local function leftRelease(e)
  if press.dragged then
    local box = boxOf(e.x, e.y)
    select(picture.inBox(box[1], box[2], box[3], box[4]), e.shift)
  else
    leftClick(e, UI.state())
  end
  press = nil
end

local function key(e)
  if e.key == ESCAPE and open and UI.state().mode == DEFAULT then
    show(false)
    return true
  end
  if e.key ~= KEY or e.shift or e.ctrl or e.alt then return end
  if not e.repeated then show(not open) end
  return true
end

local function wheel(e)
  if not WHEEL then return end
  if open and e.steps > 0 then
    closeAt(e.x, e.y)
    return true
  elseif not open and e.steps < 0 then
    show(true)
    return true
  end
end

local function button(e)
  if not fit.inView(e.x, e.y) then return end
  picture.read()
  local state = UI.state()
  if state.mode ~= DEFAULT then
    lastPress = nil
    if e.button == LEFT or e.button == RIGHT then held = {x = e.x, y = e.y} end
    return
  end
  if e.button == LEFT then
    leftPress(e)
    return true
  elseif e.button == RIGHT then
    if state.rightClick then giveDefault(e)
    elseif not e.ctrl and fit.toPicture(e.x, e.y) then UI.select({}) end
    return true
  end
end

Client.on("input", function(e)
  pointer.x, pointer.y = e.x, e.y
  if e.type == "keydown" then return key(e) end
  if e.type == "wheel" then return wheel(e) end
  if not open then return end
  if e.type == "down" then return button(e) end
  if not press then return end
  if math.abs(e.x - press.x) > DRAG_PIXELS or math.abs(e.y - press.y) > DRAG_PIXELS then press.dragged = true end
  if e.type == "up" and e.button == LEFT then leftRelease(e) end
end)

Client.on("frame", function()
  if not open then return end
  if fit.update(UI.state()) then
    resized = true
    picture.forget()
    UI.cover(true, fit.x, fit.y, fit.w, fit.h)
  end
  picture.read()
  -- A press the game handles uses the place that is pointed in its frame, wherever the pointer went after it.
  local at = held or pointer
  held = nil
  local x, y, z
  if fit.inView(at.x, at.y) then x, y, z = fit.toGround(at.x, at.y) end
  pointer.place = x ~= nil
  if x then UI.pointAt(x, y, z, (picture.pick(at.x, at.y))) else UI.pointAt() end
end)

Client.on("draw", function()
  if not open then return end
  picture.draw(UI.state(), pointer, press and press.dragged and boxOf(pointer.x, pointer.y), resized)
  resized = false
end)
