-- A weapon whose nottounderwater key is a non-zero number refuses every submerged candidate.
local function applies(weapon)
  return (tonumber(WeaponDefs[weapon].custom.nottounderwater) or 0) ~= 0
end

Mod.on("CanTarget", function(shooter, slot, weapon, items)
  if not applies(weapon) then return nil end
  local out = {}
  for i = 1, #items do
    if Unit.submerged(items[i]) then out[i] = false end
  end
  return out
end, {key = "nottounderwater"})
