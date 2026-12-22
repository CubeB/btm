-- TransportedSelfDestructAs names the weapon a unit sets off when it self-destructs while carried, or its carrier does. An
-- unknown name leaves the engine's.
Mod.on("DeathWeapon", function(unit, selfdestruct, carried, ty)
  if carried == 1 and selfdestruct == 1 then return Weapon.find(UnitDefs[ty].custom.transportedselfdestructas) end
end, {key = "transportedselfdestructas"})
