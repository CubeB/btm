local METAL_RADIUS, WRECK_RADIUS = Client.setting(1), Client.setting(2)
local RECLAIM = 12
local MAX_SITES = 256

local extractors = {}

local function extractor(type)
  local e = extractors[type]
  if e == nil then
    local d = UnitDefs[type]
    e = d and d.extractsMetal > 0 and {w = d.footprintX, h = d.footprintZ} or false
    extractors[type] = e
  end
  return e
end

-- The sites around (cx, cz) with metal, best first. Each is packed as metal, distance, north, west from the high bits
-- down, so that a plain integer sort gives the order.
local function ranked(e, cx, cz)
  local r = METAL_RADIUS
  local w, h = e.w + 2 * r, e.h + 2 * r
  local bytes = Map.metal(cx - r, cz - r, w, h)
  local sums, stride = {}, w + 1
  for i = 1, stride do sums[i] = 0 end
  for z = 1, h do
    local row, at = 0, z * stride + 1
    sums[at] = 0
    for x = 1, w do
      row = row + bytes:byte((z - 1) * w + x)
      sums[at + x] = sums[at + x - stride] + row
    end
  end

  local mapW, mapH = Map.size()
  local keys = {}
  for z = 0, 2 * r do
    for x = 0, 2 * r do
      local sx, sz = cx - r + x, cz - r + z
      if sx >= 0 and sz >= 0 and sx + e.w <= mapW and sz + e.h <= mapH then
        local a = z * stride + x + 1
        local b = a + e.h * stride
        local metal = sums[b + e.w] - sums[a + e.w] - sums[b] + sums[a]
        if metal > 0 then
          local dx, dz = x - r, z - r
          keys[#keys + 1] = -metal << 32 | (dx * dx + dz * dz) << 16 | z << 8 | x
        end
      end
    end
  end
  table.sort(keys)

  local sites = {}
  for i, k in ipairs(keys) do
    sites[2 * i - 1], sites[2 * i] = cx - r + (k & 255), cz - r + (k >> 8 & 255)
  end
  return sites
end

local function firstValid(type, sites)
  for from = 1, #sites, 2 * MAX_SITES do
    local batch = table.move(sites, from, math.min(from + 2 * MAX_SITES - 1, #sites), 1, {})
    local valid = Site.test(type, batch)
    for i = 1, #batch // 2 do
      if valid[i] then return batch[2 * i - 1], batch[2 * i] end
    end
  end
end

local site = {}

if METAL_RADIUS > 0 then
  Client.on("site", function(t)
    if t.alt or t.covered then return end
    local e = extractor(t.type)
    if not e then return end
    if site.type ~= t.type or site.cx ~= t.cx or site.cz ~= t.cz then
      site = {type = t.type, cx = t.cx, cz = t.cz, sites = ranked(e, t.cx, t.cz)}
    end
    local tick = Client.tick()
    if site.tick ~= tick then
      site.x, site.z = firstValid(t.type, site.sites)
      site.tick = tick
    end
    if site.x and (site.x ~= t.cx or site.z ~= t.cz) then return site.x, site.z end
  end)
end

local reclaimable = {}
local wrecks = {}

local function wreckSize(type)
  local s = reclaimable[type]
  if s == nil then
    local d = FeatureDefs[type]
    s = d and d.reclaimable and {w = d.footprintX, h = d.footprintZ} or false
    reclaimable[type] = s
  end
  return s
end

-- Places are compared as they are seen, at z - y / 2: a wreck under water is drawn well away from the point of the surface
-- that the pointer is over.
local function nearestWreck(x, y, z)
  local tick = Client.tick()
  if wrecks.tick ~= tick then
    wrecks = {tick = tick}
    local f = View.features({"type", "cx", "cz", "y"})
    for i = 1, f.n do
      local s = wreckSize(f.type[i])
      if s then wrecks[#wrecks + 1] = {cx = f.cx[i], cz = f.cz[i], w = s.w, h = s.h, top = 16 * f.cz[i] - f.y[i] // 2} end
    end
  end

  local limit, sz = 16 * WRECK_RADIUS, z - y // 2
  local best, bestD
  for i = 1, #wrecks do
    local f = wrecks[i]
    local dx = math.max(16 * f.cx - x, 0, x - 16 * (f.cx + f.w) + 1)
    local dz = math.max(f.top - sz, 0, sz - f.top - 16 * f.h + 1)
    if dx <= limit and dz <= limit then
      local d = dx * dx + dz * dz
      if not best or d < bestD or d == bestD and (f.cz < best.cz or f.cz == best.cz and f.cx < best.cx) then
        best, bestD = f, d
      end
    end
  end
  return best
end

if WRECK_RADIUS > 0 then
  Client.on("point", function(t)
    if t.mode ~= RECLAIM or t.alt or t.covered or t.hover or t.hoverFeature then return end
    local f = nearestWreck(t.x, t.y, t.z)
    if f then return 8 * (2 * f.cx + f.w), 8 * (2 * f.cz + f.h) end
  end)
end
