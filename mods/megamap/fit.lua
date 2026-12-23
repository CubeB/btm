-- Where the map's picture lies on the screen, and the way between its pixels, world pixels and the ground.

Megamap = {}

local fit = {}
Megamap.fit = fit

local cellsW, cellsH, seaLevel = Map.size()
local worldW, worldH = cellsW * 16, cellsH * 16

-- As large as fits the battle rect of the state with the map's proportions, centred. True when it changed.
function fit.update(state)
  if fit.viewX == state.viewX and fit.viewY == state.viewY and fit.viewW == state.viewW and fit.viewH == state.viewH then
    return false
  end
  fit.viewX, fit.viewY, fit.viewW, fit.viewH = state.viewX, state.viewY, state.viewW, state.viewH
  local w, h = state.viewW, state.viewW * worldH // worldW
  if h > state.viewH then w, h = state.viewH * worldW // worldH, state.viewH end
  fit.w, fit.h = math.max(w, 1), math.max(h, 1)
  fit.x = state.viewX + (state.viewW - fit.w) // 2
  fit.y = state.viewY + (state.viewH - fit.h) // 2
  fit.worldW, fit.worldH = worldW, worldH
  fit.dot = state.viewH >= 832 and 5 or 3
  fit.block = 2 * fit.dot - 1
  return true
end

-- The ground's picture is the one the battle view shows, where a point of height y is drawn y / 2 further north.
function fit.toScreen(x, y, z)
  return fit.x + x * fit.w // worldW, fit.y + (z - y // 2) * fit.h // worldH
end

function fit.length(world)
  return world * fit.w // worldW
end

function fit.inView(sx, sy)
  return sx >= fit.viewX and sy >= fit.viewY and sx < fit.viewX + fit.viewW and sy < fit.viewY + fit.viewH
end

-- The world pixel of the flat picture at a screen point, or nil outside the picture.
function fit.toPicture(sx, sy)
  local px, py = sx - fit.x, sy - fit.y
  if px < 0 or py < 0 or px >= fit.w or py >= fit.h then return nil end
  return (2 * px + 1) * worldW // (2 * fit.w), (2 * py + 1) * worldH // (2 * fit.h)
end

-- The ground a screen point shows, or nil outside the picture. Heights go to 255, so it lies at most 127 further south,
-- and of several places drawn at one point the southernmost hides the others.
function fit.toGround(sx, sy)
  local x, flat = fit.toPicture(sx, sy)
  if not x then return nil end
  local function covers(z)
    return z - math.max(Map.height(x, z), seaLevel) // 2 <= flat
  end
  local last = math.min(flat + 127, worldH - 1)
  local z = last
  while z > flat and not covers(z) do z = z - 8 end
  if z < flat then z = flat end
  for south = math.min(z + 7, last), z + 1, -1 do
    if covers(south) then z = south break end
  end
  return x, math.max(Map.height(x, z), seaLevel), z
end
