-- VeterancyAccuracyBuffRate is the kills that each step of accuracy takes, 12 in the engine. A rate below 1 or that is no
-- number leaves the engine's.
local ACCURACY = 3

Mod.on("VeterancyLevel", function(unit, use, ty)
  if use ~= ACCURACY then return nil end
  local rate = tonumber(UnitDefs[ty].custom.veterancyaccuracybuffrate)
  if rate and rate >= 1 then return math.floor(Unit.kills(unit) / rate) end
end, {key = "veterancyaccuracybuffrate"})
