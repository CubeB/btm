-- VeterancyThresholds lists the kills needed for each veteran level: the level is how many of them the unit has reached, so
-- their order doesn't matter and a repeated one counts twice. Text that is no number is skipped; with no number at all the
-- engine's level stands.
local ACCURACY = 3
local types = {}

local function thresholds(ty)
  local list = types[ty]
  if not list then
    list = {}
    for word in UnitDefs[ty].custom.veterancythresholds:gmatch("[^%s,]+") do
      list[#list + 1] = tonumber(word)
    end
    types[ty] = list
  end
  return list
end

Mod.on("VeterancyLevel", function(unit, use, ty)
  if use == ACCURACY then return nil end
  local list, kills, level = thresholds(ty), Unit.kills(unit), 0
  if #list == 0 then return nil end
  for i = 1, #list do
    if kills >= list[i] then level = level + 1 end
  end
  return level
end, {key = "veterancythresholds"})
