-- A weapon whose notoverwater key is a non-zero number does nothing while its own unit is over water.
Mod.on("CanFire", function(unit, slot, weapon, target)
  local on = (tonumber(WeaponDefs[weapon].custom.notoverwater) or 0) ~= 0
  if on and Unit.overwater(unit) then return false end
end, {key = "notoverwater"})
