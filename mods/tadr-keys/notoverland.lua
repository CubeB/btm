-- A weapon whose notoverland key is a non-zero number does nothing while its own unit is over land.
Mod.on("CanFire", function(unit, slot, weapon, target)
  local on = (tonumber(WeaponDefs[weapon].custom.notoverland) or 0) ~= 0
  if on and Unit.overwater(unit) == false then return false end
end, {key = "notoverland"})
