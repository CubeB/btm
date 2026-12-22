-- Unit values of this mod for unit scripts (COB), beside the built-in ones:
--   get_unit_value(5000)     this unit's tally
--   set_unit_value(5001, n)  adds n to this unit's tally
-- The tallies live in the store, 4 bytes per unit number, so the sync hash covers them and a saved game keeps them.

local TALLY, ADD = 5000, 5001

local function tally(u)
  local bytes = Store.read(Mod.index, 4 * u, 4)
  return bytes and string.unpack("<i4", bytes) or 0
end

Mod.on("CobGetValue", function(u, n)
  if u >= 0 then return tally(u) end
end, {subjects = {TALLY}})

Mod.on("CobSetValue", function(u, n, v)
  if u >= 0 then Store.write(4 * u, string.pack("<I4", (tally(u) + v) & 0xffffffff)) end
end, {subjects = {ADD}})
