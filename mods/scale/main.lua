-- As the choices of mod.json.
local UI_SCALES = {1, 1.25, 1.5, 1.75, 2, 2.5, 3, 4}
local VIEW_SCALES = {0.5, 0.6, 0.75, 1, 1.25, 1.5, 1.75, 2, 2.5, 3, 4}
local UI_SCALE, VIEW_SCALE = UI_SCALES[Client.setting(1) + 1], VIEW_SCALES[Client.setting(2) + 1]
local WHEEL, KEYS = Client.setting(3) ~= 0, Client.setting(4) ~= 0

local MIDDLE = 3
local PLUS, MINUS = {[187] = true, [107] = true}, {[189] = true, [109] = true}
local UI_STEP, WHEEL_STEP = 0.25, 1.15

UI.scale(UI_SCALE)
UI.zoom(VIEW_SCALE)

local function overView(e)
  local s = UI.state()
  return e.x >= s.viewX and e.y >= s.viewY and e.x < s.viewX + s.viewW and e.y < s.viewY + s.viewH
end

Client.on("input", function(e)
  if e.type == "keydown" and KEYS and e.ctrl and (PLUS[e.key] or MINUS[e.key]) then
    local steps = UI.state().scale / UI_STEP
    steps = PLUS[e.key] and math.floor(steps + 0.01) + 1 or math.ceil(steps - 0.01) - 1
    UI.scale(math.max(steps, 4) * UI_STEP)
    return true
  end
  -- A mod that covers the view shows the whole map there, and the wheel is its own.
  if not WHEEL or UI.state().covered then return end
  if e.type == "wheel" and overView(e) then
    UI.zoom(UI.state().zoom * WHEEL_STEP ^ e.steps, e.x, e.y)
    return true
  elseif e.type == "down" and e.button == MIDDLE and overView(e) then
    UI.zoom(VIEW_SCALE, e.x, e.y)
    return true
  end
end)
