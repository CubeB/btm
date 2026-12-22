-- A weapon whose nottoair key is a non-zero number refuses every flying candidate. A landed aircraft is not flying
-- (its movement mode is not 2), so it stays a target.
local keyed = {}

local function applies(weapon)
  local on = keyed[weapon]
  if on == nil then
    local v = tonumber(WeaponDefs[weapon].custom.nottoair)
    on = v ~= nil and v ~= 0
    keyed[weapon] = on
  end
  return on
end

Mod.on("CanTarget", function(shooter, slot, weapon, items)
  if not applies(weapon) then return nil end
  local flying, out = Unit.flying, {}
  for i = 1, #items do
    if flying(items[i]) then out[i] = false end
  end
  return out
end, {key = "nottoair"})
