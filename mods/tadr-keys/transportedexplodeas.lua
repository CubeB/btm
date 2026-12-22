-- TransportedExplodeAs names the weapon a unit sets off when it dies while carried. An unknown name leaves the engine's.
Mod.on("DeathWeapon", function(unit, selfdestruct, carried, ty)
  if carried == 1 and selfdestruct == 0 then return Weapon.find(UnitDefs[ty].custom.transportedexplodeas) end
end, {key = "transportedexplodeas"})
