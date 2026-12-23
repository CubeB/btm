-- The icons of a mod that ships an iconcfg.ini, by type and owner. A group is what is drawn with one image, or as dots of one
-- size: the lists its drawing call takes, filled anew each tick.

local fit = Megamap.fit
local icons = {}
Megamap.icons = icons

local WHITE = 255

local function read(path)
  local text = Client.file(path)
  if not text then return nil end
  local config, section = {icon = {}, option = {}}, nil
  for line in text:gmatch("[^\r\n]+") do
    line = line:gsub(";.*", ""):match("^%s*(.-)%s*$")
    local name = line:match("^%[%s*(.-)%s*%]$")
    if name then
      section = name:lower()
      if section == "icon" then config.listed = true end
    else
      local key, value = line:match("^(.-)%s*=%s*(.*)$")
      if key and section == "icon" then
        config.icon[#config.icon + 1] = {category = key:upper(), file = value}
      elseif key and section == "option" then
        config.option[key:lower()] = value
      end
    end
  end
  return config
end

local folder, config = "Icon/", read("Icon/iconcfg.ini")
if not config then folder, config = "", read("iconcfg.ini") end

local option = config and config.option or {}
local function colour(name, default)
  local n = math.tointeger(tonumber(option[name]))
  return n and n >= 0 and n <= 255 and n or default
end
local FILL, CLEAR = colour("fillcolor", 0), colour("transparentcolor", 9)
local SELECTED, HOVER = colour("selectedcolor", 89), colour("hovercolor", 84)
icons.circleHover = (option.usecirclehover or ""):lower() == "true"

local listed = config and config.listed and (option.usedefaulticon or ""):lower() ~= "true"

local bases = {}
local function base(file)
  if not config or not file then return nil end
  local key = file:upper()
  if bases[key] == nil then
    local image = Image.pcx(folder .. file, CLEAR)
    if image then
      local w, h = Image.size(image)
      bases[key] = {image = image, left = w // 2, top = h // 2, reach = math.max(w, h) // 2, tints = {}}
    else
      bases[key] = false
    end
  end
  return bases[key] or nil
end

local function first(...)
  for i = 1, select("#", ...) do
    local found = base((select(i, ...)))
    if found then return found end
  end
end

local function special(category)
  for _, entry in ipairs(config and config.icon or {}) do
    if entry.category == category then return entry.file end
  end
end

local function pictureOf(def)
  if not config then return nil end
  local words = def.categories or {}
  local commander = words.COMMANDER or words.CTRL_C
  local side = commander and def.side and base(def.side .. ".pcx")
  if side then return side end
  if listed then
    for _, entry in ipairs(config.icon) do
      if words[entry.category] then return first(entry.file, special("UNKNOW"), special("UNKNOWN")) end
    end
    return first(special("UNKNOW"), special("UNKNOWN"))
  end
  local name
  if commander then name = "COMMANDER"
  elseif def.flying then name = def.builder and "AIRCONS" or "AIRCRAFTCOMBAT"
  elseif def.mobile then name = def.builder and "CONS" or "MOBILECOMBAT"
  else name = def.builder and "FACTORY" or "BUILDING" end
  return first(name .. ".PCX", "UNKNOWN.PCX")
end

local groups = {}
local function newGroup(fields)
  fields.xs, fields.ys, fields.n, fields.last = {}, {}, 0, 0
  groups[#groups + 1] = fields
  return fields
end

-- A copy of an image with the colours of a use, or nil past the images a mod may hold. The owner's colour goes in last: it can be
-- one of the colours that are taken out.
local function tint(picture, owner, selected, hovered)
  local image = picture.image
  local function change(from, to)
    if not image or from == to then return end
    local copy = Image.recolor(image, from, to)
    if image ~= picture.image then Image.free(image) end
    image = copy
  end
  if not selected then change(SELECTED, CLEAR) end
  if not hovered then change(HOVER, CLEAR) end
  change(FILL, owner)
  return image
end

local dots = {}
local function dotGroup(size)
  if not dots[size] then
    dots[size] = newGroup({size = size, colours = {}, left = 0, top = 0, reach = size // 2})
  end
  return dots[size]
end

local colours = {}
local function colourOf(owner)
  local c = colours[owner]
  if not c then
    c = Draw.color(owner)
    colours[owner] = c
  end
  return c
end
icons.colourOf = colourOf

local function group(picture, size, owner, selected)
  if not picture then return dotGroup(size) end
  local key = 2 * owner + (selected and 1 or 0)
  local g = picture.tints[key]
  if not g then
    local image = tint(picture, colourOf(owner), selected, false)
    -- The picture's own image is freed with none of the uses, so a use may be that image itself.
    g = image and newGroup({image = image, left = picture.left, top = picture.top, reach = picture.reach}) or dotGroup(size)
    picture.tints[key] = g
  end
  return g
end

local types = {}
local function typeInfo(kind)
  local info = types[kind]
  if not info then
    local def = UnitDefs[kind] or {}
    info = {def = def, picture = pictureOf(def), size = def.mobile and fit.dot or fit.block, plain = {}, chosen = {}}
    types[kind] = info
  end
  return info
end
icons.typeInfo = typeInfo

function icons.ofUnit(kind, owner, selected)
  local info = types[kind] or typeInfo(kind)
  local uses = selected and info.chosen or info.plain
  local g = uses[owner]
  if not g then
    g = group(info.picture, info.size, owner, selected)
    uses[owner] = g
  end
  return g
end

local contactPicture, contacts
function icons.ofContact(owner)
  if not contacts then
    contacts = {}
    if listed then contactPicture = first(special("NOTHING"), special("UNKNOW"), special("UNKNOWN"))
    else contactPicture = first("NONE.PCX", "UNKNOWN.PCX") end
  end
  local g = contacts[owner]
  if not g then
    g = group(contactPicture, fit.dot, owner, false)
    contacts[owner] = g
  end
  return g
end

local nuke
function icons.nuke()
  if nuke == nil then
    local picture = first(listed and special("NUKEICON") or "NUKEICON.PCX")
    local image = picture and tint(picture, WHITE, false, false)
    nuke = image and {image = image, left = picture.left, top = picture.top} or false
  end
  return nuke or nil
end

-- Images are capped, and one unit is pointed at at a time: only the last one's image is kept.
local hovered = {}
function icons.drawHover(kind, owner, selected, x, y)
  local picture = kind and typeInfo(kind).picture or not kind and contactPicture
  if not picture then return false end
  if hovered.picture ~= picture or hovered.owner ~= owner or hovered.selected ~= selected then
    if hovered.image and hovered.image ~= hovered.picture.image then Image.free(hovered.image) end
    hovered.picture, hovered.owner, hovered.selected = picture, owner, selected
    hovered.image = tint(picture, colourOf(owner), selected, true)
  end
  if hovered.image then Draw.image(hovered.image, x - picture.left, y - picture.top) end
  return hovered.image ~= nil
end

function icons.clear()
  for i = 1, #groups do groups[i].n = 0 end
end

-- The drawing calls go by the lists' lengths, so what an earlier tick left past the end is cut off.
function icons.trim()
  for i = 1, #groups do
    local g = groups[i]
    for k = g.n + 1, g.last do
      g.xs[k], g.ys[k] = nil, nil
      if g.colours then g.colours[k] = nil end
    end
    g.last = g.n
  end
end

function icons.draw()
  for i = 1, #groups do
    local g = groups[i]
    if g.n > 0 then
      if g.image then Draw.images(g.image, g.xs, g.ys)
      else Draw.dots(g.xs, g.ys, g.colours, g.size) end
    end
  end
end
