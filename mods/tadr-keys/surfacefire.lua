-- A water weapon whose surfacefire key is a non-zero number reaches targets above the water, and its projectile keeps its
-- propulsion when it leaves the water.
local function applies(weapon)
  return (tonumber(WeaponDefs[weapon].custom.surfacefire) or 0) ~= 0
end

Mod.on("CanReachOutOfWater", function(shooter, slot, weapon, target)
  if applies(weapon) then return true end
end, {key = "surfacefire"})

Mod.on("ProjectileLeavesWater", function(shooter, weapon, target)
  if applies(weapon) then return true end
end, {key = "surfacefire"})
