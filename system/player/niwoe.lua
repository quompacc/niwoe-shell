-- NIWOE's controls for mpv: the look of the image viewer. Loaded by
-- niwoe-player, which hands over colours, sizes and texts. Everything is
-- counted in logical pixels; `scale` turns them into mpv's.

local assdraw = require "mp.assdraw"
local options = require "mp.options"

-- Names and kinds only: every value comes from niwoe-player, which takes
-- them from niwoe-tokens.
local o = {
    program = "",
    colors = "",
    surface = "00000000",
    frame = "00000000",
    text = "00000000",
    dim = "00000000",
    accent = "00000000",
    hover = "00000000",
    pressed = "00000000",
    ground = "00000000",
    font = "sans-serif",
    t_audio = "AUDIO",
    t_subtitles = "SUBTITLES",
    t_speed = "SPEED",
    t_off = "Off",
    language = "en",
    t_track = "Track",
    t_empty = "",
    t_error = "",
    margin = 0,
    bar_height = 0,
    bar_pad = 0,
    button = 0,
    icon = 0,
    radius = 0,
    button_radius = 0,
    label_size = 0,
    note_size = 0,
    hide_after = 0,
    window_height = 0,
    window_end = 0,
    window_icon = 0,
    window_button = 0,
    window_disc = 0,
    disc = "00000000",
    disc_hover = "00000000",
    disc_pressed = "00000000",
    minimize = false,
    fill = false,
}
options.read_options(o, "niwoe")

-- libass counts a font's size by its line, not by its em.
local LINE = 1.21
local BAR_MAX = 760
local MENU_WIDTH = 260
local ROW = 30
local SPEEDS = { 0.75, 1, 1.25, 1.5, 2 }

local overlay = mp.create_osd_overlay("ass-events")
local ruler = mp.create_osd_overlay("ass-events")
ruler.compute_bounds = true
ruler.hidden = true

local state = {
    w = 0, h = 0, scale = 1,
    x = -1, y = -1, inside = false,
    awake = false, menu = false, scroll = 0,
    drag = nil, held = nil,
    failed = false, zones = {}, shown = nil,
}
local p = {}

-- Drawing ----------------------------------------------------------------

local function ink(rgba, tag)
    local r, g, b, a = rgba:match("(%x%x)(%x%x)(%x%x)(%x%x)")
    return string.format("\\%dc&H%s%s%s&\\%da&H%02X&", tag, b, g, r, tag, 255 - tonumber(a, 16))
end

local Canvas = {}
Canvas.__index = Canvas

function Canvas.new()
    return setmetatable({ lines = {} }, Canvas)
end

function Canvas:add(line)
    self.lines[#self.lines + 1] = line
end

-- A rectangle with round corners; `edge` is the colour of a fine line.
function Canvas:rect(x, y, w, h, radius, color, edge)
    if w <= 0 or h <= 0 then return end
    local a = assdraw.ass_new()
    a:draw_start()
    local r = math.min(radius, w / 2, h / 2)
    if r > 0 then a:round_rect_cw(0, 0, w, h, r) else a:rect_cw(0, 0, w, h) end
    a:draw_stop()
    local border = edge and ("\\bord0.5" .. ink(edge, 3)) or "\\bord0"
    self:add(string.format("{\\an7\\pos(%g,%g)\\shad0%s%s}%s", x, y, border, ink(color, 1), a.text))
end

-- Polygons on a grid of 24, `size` wide, centred on (cx, cy).
function Canvas:shape(polygons, cx, cy, size, color)
    local k = size / 24
    local out = {}
    for _, points in ipairs(polygons) do
        for i = 1, #points, 2 do
            out[#out + 1] = string.format("%s %.2f %.2f", i == 1 and "m" or "l",
                points[i] * k, points[i + 1] * k)
        end
    end
    self:add(string.format("{\\an7\\pos(%g,%g)\\bord0\\shad0%s\\p1}%s{\\p0}",
        cx - size / 2, cy - size / 2, ink(color, 1), table.concat(out, " ")))
end

local function plain(text)
    return (tostring(text):gsub("[\r\n]", " "):gsub("\\", "\\\226\129\160"):gsub("{", "\\{"))
end

local function styled(text, size, color, align, x, y)
    return string.format("{\\an%d\\pos(%g,%g)\\fn%s\\fs%g\\bord0\\shad0\\q2%s}%s",
        align, x, y, o.font, size * LINE, ink(color, 1), plain(text))
end

function Canvas:text(text, size, color, align, x, y)
    self:add(styled(text, size, color, align, x, y))
end

local widths, known, measured = {}, 0, 0
local function width(text, size)
    -- Cut off by a narrower window: measure again.
    if measured ~= state.w then widths, known, measured = {}, 0, state.w end
    local key = size .. text
    if not widths[key] then
        if known > 200 then widths, known = {}, 0 end
        -- At its size on the screen: what is drawn is measured.
        ruler.res_x, ruler.res_y = state.w, state.h
        -- Against the right edge: libass pads its pictures there, so only the
        -- left end of a text is exact. Longer than the window counts as that.
        ruler.data = styled(text, size, o.text, 9, state.w, 0)
        local box = ruler:update()
        local w = box and box.x0 and math.ceil(state.w - box.x0) or #text * size * 0.6
        widths[key], known = w, known + 1
    end
    return widths[key]
end

-- `text` cut to `room`, by whole characters.
local function fitting(text, size, room)
    if width(text, size) <= room then return text end
    local chars = {}
    for c in text:gmatch("[%z\1-\127\194-\244][\128-\191]*") do chars[#chars + 1] = c end
    local low, high = 0, #chars
    while low < high do
        local mid = math.ceil((low + high) / 2)
        if width(table.concat(chars, "", 1, mid) .. "…", size) <= room then
            low = mid
        else
            high = mid - 1
        end
    end
    return table.concat(chars, "", 1, low) .. "…"
end

-- Symbols, on the 24-unit grid of the shell's own ones --------------------

local function stroke(x0, y0, x1, y1, w)
    w = w or 1.7
    local dx, dy = x1 - x0, y1 - y0
    local len = math.sqrt(dx * dx + dy * dy)
    local nx, ny = -dy / len * w / 2, dx / len * w / 2
    return { x0 + nx, y0 + ny, x1 + nx, y1 + ny, x1 - nx, y1 - ny, x0 - nx, y0 - ny }
end

local function box(x0, y0, x1, y1)
    return { x0, y0, x1, y0, x1, y1, x0, y1 }
end

-- A part of a ring around (cx, cy), from angle a to b.
local function arc(cx, cy, r, a, b)
    local points, back = {}, {}
    for i = 0, 10 do
        local t = a + (b - a) * i / 10
        points[#points + 1] = cx + (r + 0.85) * math.cos(t)
        points[#points + 1] = cy + (r + 0.85) * math.sin(t)
        table.insert(back, 1, cy + (r - 0.85) * math.sin(t))
        table.insert(back, 1, cx + (r - 0.85) * math.cos(t))
    end
    for _, v in ipairs(back) do points[#points + 1] = v end
    return points
end

local SPEAKER = { 3, 9, 7, 9, 12, 5, 12, 19, 7, 15, 3, 15 }
local signs = {
    play = { { 7, 4, 20, 12, 7, 20 } },
    pause = { box(6, 4, 10, 20), box(14, 4, 18, 20) },
    previous = { box(5, 5, 7, 19), { 19, 5, 8, 12, 19, 19 } },
    next = { { 5, 5, 16, 12, 5, 19 }, box(17, 5, 19, 19) },
    close = { stroke(6.5, 6.5, 17.5, 17.5, 1.5), stroke(17.5, 6.5, 6.5, 17.5, 1.5) },
    minimize = { stroke(5, 12, 19, 12, 1.5) },
    fill = { stroke(5, 5, 19, 5, 1.5), stroke(19, 5, 19, 19, 1.5), stroke(19, 19, 5, 19, 1.5),
        stroke(5, 19, 5, 5, 1.5) },
    muted = { SPEAKER, stroke(15.5, 9, 21.5, 15), stroke(21.5, 9, 15.5, 15) },
    quiet = { SPEAKER, arc(12, 12, 4.5, -0.8, 0.8) },
    loud = { SPEAKER, arc(12, 12, 4.5, -0.8, 0.8), arc(12, 12, 8.5, -0.8, 0.8) },
    tracks = {
        stroke(4, 6, 20, 6), stroke(4, 12, 20, 12), stroke(4, 18, 20, 18),
        box(13.5, 3.5, 17, 8.5), box(6.5, 9.5, 10, 14.5), box(11.5, 15.5, 15, 20.5),
    },
    subtitles = {
        stroke(3, 5, 21, 5), stroke(21, 5, 21, 19), stroke(21, 19, 3, 19), stroke(3, 19, 3, 5),
        stroke(6.5, 12, 11, 12), stroke(13, 12, 17.5, 12), stroke(6.5, 15.5, 14, 15.5),
    },
    restore = {
        stroke(9, 9, 20, 9, 1.5), stroke(20, 9, 20, 20, 1.5), stroke(20, 20, 9, 20, 1.5),
        stroke(9, 20, 9, 9, 1.5), stroke(15, 9, 15, 4, 1.5), stroke(15, 4, 4, 4, 1.5),
        stroke(4, 4, 4, 15, 1.5), stroke(4, 15, 9, 15, 1.5),
    },
    full = {
        stroke(4, 4, 9, 4), stroke(4, 4, 4, 9), stroke(20, 4, 15, 4), stroke(20, 4, 20, 9),
        stroke(4, 20, 9, 20), stroke(4, 20, 4, 15), stroke(20, 20, 15, 20), stroke(20, 20, 20, 15),
    },
    check = { stroke(5, 12.5, 10, 17.5), stroke(9.4, 17.5, 19, 7) },
    music = { arc(6, 18, 2.2, 0, 6.29), arc(18, 16, 2.2, 0, 6.29), stroke(9, 18, 9, 5),
        stroke(21, 16, 21, 3), stroke(9, 5, 21, 3) },
}

-- What there is to show ---------------------------------------------------

local function clock(seconds)
    seconds = math.max(0, math.floor(seconds or 0))
    local h, m, s = math.floor(seconds / 3600), math.floor(seconds / 60) % 60, seconds % 60
    if h > 0 then return string.format("%d:%02d:%02d", h, m, s) end
    return string.format("%d:%02d", m, s)
end

-- A moving picture, not the cover of an album.
local function film()
    for _, t in ipairs(p["track-list"] or {}) do
        if t.type == "video" and t.selected and not t.albumart and not t.image then return true end
    end
    return false
end

local function pictured()
    for _, t in ipairs(p["track-list"] or {}) do
        if t.type == "video" and t.selected then return true end
    end
    return false
end

local function idle()
    return p["idle-active"] == true
end

local function visible()
    return state.awake or state.menu or state.drag ~= nil or (not pictured() and not idle())
end

local function track_label(t)
    local parts = {}
    if t.title then parts[#parts + 1] = t.title end
    if t.lang then parts[#parts + 1] = t.lang:upper() end
    if #parts == 0 then parts[1] = o.t_track .. " " .. t.id end
    if t.type == "audio" and t["demux-channel-count"] and t["demux-channel-count"] > 2 then
        parts[#parts + 1] = (t["demux-channels"] or ""):match("^[%d%.]+") or nil
    end
    return table.concat(parts, " · ")
end

-- Subtitles are off until somebody wants them, and then stay for the files
-- that follow. The menu tells which there are, the button only on or off.
local CODES = { de = { de = true, deu = true, ger = true }, en = { en = true, eng = true } }

-- Music has none: a text of the same name beside a song belongs to a film.
local function subtitles()
    local all, on = {}, nil
    if not film() then return all, on end
    for _, t in ipairs(p["track-list"] or {}) do
        if t.type == "sub" then
            all[#all + 1] = t
            if t.selected then on = t end
        end
    end
    return all, on
end

-- The user's language first, whole ones before those for foreign passages
-- only, then the file that lies beside the film.
local function best_subtitles(all)
    local own, best, most = CODES[o.language] or {}, nil, -1
    for _, t in ipairs(all) do
        local lang = (t.lang or ""):lower():match("^%a+")
        local worth = (own[lang] and 8 or 0) + (t.forced and 0 or 4) + (t.external and 2 or 0)
            + (t.default and 1 or 0)
        if worth > most then best, most = t, worth end
    end
    return best
end

local function show_subtitles(id)
    state.subtitles = id ~= nil
    if id then
        state.chosen = id
        mp.set_property_bool("sub-visibility", true)
        mp.set_property_number("sid", id)
    else
        mp.set_property("sid", "no")
    end
end

local function toggle_subtitles()
    local all, on = subtitles()
    if #all == 0 then return end
    if on and mp.get_property_bool("sub-visibility", true) then
        state.chosen = on.id
        return show_subtitles(nil)
    end
    for _, t in ipairs(all) do
        if t.id == state.chosen then return show_subtitles(t.id) end
    end
    show_subtitles(best_subtitles(all).id)
end

local function menu_rows()
    local rows = {}
    for _, kind in ipairs({ { "audio", "aid", o.t_audio }, { "sub", "sid", o.t_subtitles } }) do
        local tracks = {}
        for _, t in ipairs(p["track-list"] or {}) do
            if t.type == kind[1] and (t.type ~= "sub" or film()) then tracks[#tracks + 1] = t end
        end
        if #tracks > 0 then
            rows[#rows + 1] = { head = kind[3] }
            local any = false
            for _, t in ipairs(tracks) do any = any or t.selected end
            if kind[1] == "sub" then
                rows[#rows + 1] = { label = o.t_off, on = not any,
                    act = function() show_subtitles(nil) end }
            end
            for _, t in ipairs(tracks) do
                rows[#rows + 1] = { label = track_label(t), on = t.selected == true,
                    act = function()
                        if t.type == "sub" then return show_subtitles(t.id) end
                        mp.set_property_number(kind[2], t.id)
                    end }
            end
        end
    end
    rows[#rows + 1] = { head = o.t_speed }
    rows[#rows + 1] = { speeds = true }
    return rows
end

-- Layout and picture ------------------------------------------------------

local function hit(z, x, y)
    return x >= z.x and x < z.x + z.w and y >= z.y and y < z.y + z.h
end

local function zone_at(x, y)
    -- The last drawn lies on top.
    for i = #state.zones, 1, -1 do
        if hit(state.zones[i], x, y) then return state.zones[i] end
    end
end

local function zone(id, x, y, w, h, act)
    local z = { id = id, x = x, y = y, w = w, h = h, act = act }
    state.zones[#state.zones + 1] = z
    return z
end

local function lit(c, z, radius)
    if state.held == z.id then
        c:rect(z.x, z.y, z.w, z.h, radius or o.button_radius, o.pressed)
    elseif not state.drag and state.hover == z.id then
        c:rect(z.x, z.y, z.w, z.h, radius or o.button_radius, o.hover)
    end
end

local function button(c, id, sign, x, y, act, size, on)
    local z = zone(id, x, y, o.button, o.button, act)
    lit(c, z)
    c:shape(signs[sign], x + o.button / 2, y + o.button / 2, size or o.icon, on and o.accent or o.text)
    -- Not by the colour alone.
    if on then c:rect(x + o.button / 2 - 6, y + o.button - 5, 12, 2, 1, o.accent) end
end

local function share(z, x)
    return math.min(1, math.max(0, (x - z.x) / z.w))
end

-- A groove with what is done in the accent and a knob while in use.
local function slider(c, id, x, y, w, part, on)
    local middle = y + o.button / 2
    local z = zone(id, x, y, w, o.button)
    z.slide = on
    c:rect(x, middle - 2, w, 4, o.radius > 0 and 2 or 0, o.pressed)
    c:rect(x, middle - 2, w * part, 4, o.radius > 0 and 2 or 0, o.accent)
    if state.hover == id or state.drag == id then
        c:rect(x + w * part - 6, middle - 6, 12, 12, 6, o.text)
    end
    return z
end

local function seek_to(part, exact)
    if p.duration and p.duration > 0 then
        mp.commandv("seek", part * p.duration, "absolute", exact and "exact" or "keyframes")
        -- The end had stopped it: going back means going on.
        if p["eof-reached"] and part < 1 then mp.set_property_bool("pause", false) end
    end
end

-- What the controls lie on over a picture. Without one they lie on the
-- window itself, as in every other.
local function card(c, x, y, w, h)
    if pictured() then c:rect(x, y, w, h, o.radius, o.surface, o.frame) end
end

local function draw_title(c)
    local title = p["media-title"] or ""
    -- In the corner, at the spot they have in every window.
    local own = { { "close", "close", function() mp.command("quit") end } }
    if o.fill and not p.fullscreen then
        table.insert(own, 1, { "fill", p["window-maximized"] and "restore" or "fill",
            function() mp.command("cycle window-maximized") end })
    end
    if o.minimize then
        table.insert(own, 1, { "minimize", "minimize",
            function() mp.set_property_bool("window-minimized", true) end })
    end
    local top = (o.window_height - o.bar_height) / 2
    local side = o.window_button
    local wide = #own * side + 2 * o.bar_pad
    local corner = state.w - o.window_end + o.bar_pad - wide
    local room = corner - 2 * o.margin
    -- Without a picture the name stands in the middle.
    if title ~= "" and pictured() and room > 4 * o.bar_height then
        local text = fitting(title, o.label_size, room - 2 * o.margin)
        c:rect(o.margin, top, width(text, o.label_size) + 2 * o.margin, o.bar_height,
            o.radius, o.surface, o.frame)
        c:text(text, o.label_size, o.text, 4, 2 * o.margin, top + o.bar_height / 2)
    end
    -- As one with the ground between them, so that none is missed.
    zone("window", corner, top, wide, o.bar_height)
    card(c, corner, top, wide, o.bar_height)
    for i, b in ipairs(own) do
        local x, middle = corner + o.bar_pad + (i - 1) * side, top + o.bar_height / 2
        zone(b[1], x, middle - side / 2, side, side, b[3])
        local fill = state.held == b[1] and o.disc_pressed
            or not state.drag and state.hover == b[1] and o.disc_hover or o.disc
        local disc = o.window_disc
        c:rect(x + (side - disc) / 2, middle - disc / 2, disc, disc, disc / 2, fill)
        c:shape(signs[b[2]], x + side / 2, middle, o.window_icon, o.text)
    end
end

local function draw_bar(c)
    local w = math.min(state.w - 2 * o.margin, BAR_MAX)
    local left, top = (state.w - w) / 2, state.h - o.margin - o.bar_height
    zone("bar", left, top, w, o.bar_height)
    card(c, left, top, w, o.bar_height)
    local x, y, right = left + o.bar_pad, top + o.bar_pad, left + w - o.bar_pad
    local several = (p["playlist-count"] or 1) > 1 and w >= 480

    if several then
        button(c, "previous", "previous", x, y, function() mp.command("playlist-prev") end)
        x = x + o.button
    end
    button(c, "play", (p.pause or p["eof-reached"]) and "play" or "pause", x, y, function()
        if p["eof-reached"] then
            mp.commandv("seek", 0, "absolute")
            mp.set_property_bool("pause", false)
        else
            mp.command("cycle pause")
        end
    end)
    x = x + o.button
    if several then
        button(c, "next", "next", x, y, function() mp.command("playlist-next") end)
        x = x + o.button
    end

    right = right - o.button
    button(c, "full", "full", right, y, function() mp.command("cycle fullscreen") end)
    right = right - o.button
    button(c, "tracks", "tracks", right, y, function()
        state.menu = not state.menu
        state.scroll = 0
    end)
    local all, on = subtitles()
    if #all > 0 then
        right = right - o.button
        button(c, "subtitles", "subtitles", right, y, toggle_subtitles, nil, on ~= nil)
    end
    local volume = p.volume or 0
    if w >= 520 then
        right = right - 72
        slider(c, "volume", right, y, 60, p.mute and 0 or math.min(1, volume / 100), function(part)
            mp.set_property_bool("mute", false)
            mp.set_property_number("volume", math.floor(part * 100 + 0.5))
        end)
    end
    right = right - o.button
    local sign = (p.mute or volume == 0) and "muted" or volume < 50 and "quiet" or "loud"
    button(c, "mute", sign, right, y, function() mp.command("cycle mute") end)

    local duration = p.duration or 0
    local all = clock(duration)
    local room = width(all:gsub("%d", "0"), o.label_size) + o.margin
    local middle = top + o.bar_height / 2
    c:text(clock(p["time-pos"]), o.label_size, o.text, 6, x + room, middle)
    x = x + room + o.margin
    if duration > 0 then
        right = right - room - o.margin
        c:text(all, o.label_size, o.dim, 4, right + o.margin, middle)
        local z = slider(c, "seek", x, y, right - x,
            math.min(1, (p["time-pos"] or 0) / duration), function(part, done)
                seek_to(part, done)
            end)
        for _, chapter in ipairs(p["chapter-list"] or {}) do
            local at = chapter.time / duration
            if at > 0.001 and at < 1 then
                c:rect(x + (right - x) * at - 0.5, middle - 4, 1, 8, 0, o.dim)
            end
        end
        if state.hover == "seek" or state.drag == "seek" then
            local part = share(z, state.x)
            local text = clock(part * duration)
            local half = width(text, o.label_size) / 2 + 8
            local at = math.max(left + half, math.min(left + w - half, z.x + z.w * part))
            c:rect(at - half, top - 32, 2 * half, 26, o.button_radius, o.surface, o.frame)
            c:text(text, o.label_size, o.text, 5, at, top - 19)
        end
    end
    return left + w, top
end

local function draw_menu(c, right, bottom)
    local rows = menu_rows()
    local most = math.max(2, math.floor((bottom - 2 * o.margin - o.bar_height) / ROW))
    local count = math.min(#rows, most)
    state.scroll = math.max(0, math.min(state.scroll, #rows - count))
    local w = math.min(MENU_WIDTH, state.w - 2 * o.margin)
    local h = count * ROW + 2 * o.bar_pad
    local left, top = right - w, bottom - h - 6
    zone("menu", left, top, w, h)
    c:rect(left, top, w, h, o.radius, o.surface, o.frame)
    for i = 1, count do
        local row = rows[i + state.scroll]
        local x, y = left + o.bar_pad, top + o.bar_pad + (i - 1) * ROW
        local middle = y + ROW / 2
        if row.head then
            c:text(row.head, o.label_size - 1, o.dim, 4, x + 8, middle + 3)
        elseif row.speeds then
            local each = (w - 2 * o.bar_pad) / #SPEEDS
            for n, speed in ipairs(SPEEDS) do
                local z = zone("speed" .. n, x + (n - 1) * each, y, each, ROW,
                    function() mp.set_property_number("speed", speed) end)
                lit(c, z)
                local on = math.abs((p.speed or 1) - speed) < 0.01
                local label = tostring(speed):gsub("%.0$", "") .. "×"
                c:text(label, o.label_size, on and o.accent or o.text, 5, z.x + each / 2, middle)
            end
        else
            local z = zone("row" .. i + state.scroll, x, y, w - 2 * o.bar_pad, ROW, row.act)
            lit(c, z)
            if row.on then c:shape(signs.check, x + 16, middle, 14, o.accent) end
            local text = fitting(row.label, o.label_size, z.w - 40)
            c:text(text, o.label_size, o.text, 4, x + 32, middle)
        end
    end
end

-- Without a picture: what plays, or what to do.
local function draw_stage(c)
    local text, more
    if state.failed then
        text = o.t_error
    elseif idle() then
        text = o.t_empty
    else
        local tags = p.metadata or {}
        text = p["media-title"] or ""
        more = tags.artist or tags.ARTIST or tags.Artist
    end
    local middle = (state.h - o.bar_height) / 2
    c:shape(signs.music, state.w / 2, middle - 24, 40, o.dim)
    text = fitting(text, o.note_size, state.w - 4 * o.margin)
    c:text(text, o.note_size, o.text, 5, state.w / 2, middle + 20)
    if more then
        more = fitting(more, o.label_size, state.w - 4 * o.margin)
        c:text(more, o.label_size, o.dim, 5, state.w / 2, middle + 42)
    end
end

local function mouse_areas()
    local s = state.scale
    local any = false
    if visible() and state.w > 0 then
        local z = state.hot
        if z then
            mp.set_mouse_area(z.x * s, z.y * s, (z.x + z.w) * s, (z.y + z.h) * s, "controls")
            any = true
        end
    end
    -- Off the controls a press moves the window (mpv does that itself).
    if state.drag or state.held or state.menu then
        mp.set_mouse_area(0, 0, state.w * s, state.h * s, "controls")
        any = true
    end
    if any ~= state.bound then
        state.bound = any
        if any then
            mp.enable_key_bindings("controls")
        else
            mp.disable_key_bindings("controls")
        end
    end
end

-- Subtitles make room for the bar.
local function lift_subtitles(up)
    if up == state.lifted then return end
    if up then
        state.sub_pos = mp.get_property_number("sub-pos", 100)
        local room = (o.bar_height + o.margin) / state.h * 100
        mp.set_property_number("sub-pos", math.max(0, state.sub_pos - room))
    elseif state.sub_pos then
        mp.set_property_number("sub-pos", state.sub_pos)
    end
    state.lifted = up
end

local function render()
    state.pending = nil
    if state.w <= 0 or state.h <= 0 then return end
    state.zones = {}
    local c = Canvas.new()
    if not pictured() then draw_stage(c) end
    if visible() or (idle() and state.awake) then
        draw_title(c)
        if not idle() then
            local right, top = draw_bar(c)
            if state.menu then draw_menu(c, right, top) end
        end
    end
    -- What lies under the pointer may be new.
    local z = state.inside and zone_at(state.x, state.y) or nil
    local id = z and z.id
    state.hot = z
    if id ~= state.hover then
        state.hover = id
        return render()
    end
    mouse_areas()
    lift_subtitles(visible() and not idle())
    local data = table.concat(c.lines, "\n")
    local size = state.w .. "x" .. state.h
    if data ~= state.shown or size ~= state.size then
        state.shown, state.size = data, size
        overlay.res_x, overlay.res_y = state.w, state.h
        overlay.data = data
        overlay:update()
    end
end

-- Many things change at once: draw once for all of them.
local function draw()
    if not state.pending then
        state.pending = mp.add_timeout(0.01, render)
    end
end

-- The pointer -------------------------------------------------------------

local rest = mp.add_timeout(o.hide_after / 1000, function()
    if state.hot or state.drag then return end
    state.awake = false
    draw()
end)
rest:kill()

local function wake()
    state.awake = true
    rest:kill()
    rest:resume()
    draw()
end

mp.observe_property("mouse-pos", "native", function(_, pos)
    if not pos then return end
    local x, y = pos.x / state.scale, pos.y / state.scale
    local inside = pos.hover or state.drag ~= nil
    if not inside then
        if state.inside then
            state.inside = false
            state.awake = false
            draw()
        end
        return
    end
    if x == state.x and y == state.y and state.inside then return end
    local first = state.x < 0
    state.x, state.y, state.inside = x, y, true
    -- A window that opens under a resting pointer shows no controls.
    if first then return end
    if state.drag and state.slide then
        state.slide.slide(share(state.slide, x), false)
    end
    wake()
end)

local function press(event)
    if event.event == "down" then
        local z = zone_at(state.x, state.y)
        if not z then
            -- Beside the open menu: that closes it.
            state.menu = false
            draw()
            return
        end
        if z.slide then
            state.drag, state.slide = z.id, z
            z.slide(share(z, state.x), false)
        elseif z.act then
            state.held = z.id
        end
        mouse_areas()
        wake()
    elseif event.event == "up" then
        local z = zone_at(state.x, state.y)
        local held, slide = state.held, state.slide
        state.held, state.drag, state.slide = nil, nil, nil
        if slide then slide.slide(share(slide, state.x), true) end
        if held and z and z.id == held and z.act then z.act() end
        wake()
    end
end

local function wheel(by)
    return function()
        if state.menu and state.hot and state.hot.id ~= "bar" and state.hot.id ~= "volume" then
            state.scroll = state.scroll - by
            draw()
        else
            mp.commandv("add", "volume", 2 * by)
        end
    end
end

mp.set_key_bindings({
    { "mbtn_left", function() press({ event = "up" }) end, function() press({ event = "down" }) end },
    { "mbtn_left_dbl", "ignore" },
    { "wheel_up", wheel(1) },
    { "wheel_down", wheel(-1) },
}, "controls", "force")

-- What mpv tells ------------------------------------------------------------

for name, kind in pairs({
    ["pause"] = "bool", ["eof-reached"] = "bool", ["idle-active"] = "bool", ["mute"] = "bool",
    ["fullscreen"] = "bool", ["window-maximized"] = "bool",
    ["volume"] = "number", ["duration"] = "number", ["speed"] = "number",
    ["track-list"] = "native", ["chapter-list"] = "native", ["metadata"] = "native",
    ["media-title"] = "string", ["playlist-count"] = "number",
}) do
    mp.observe_property(name, kind, function(_, value)
        local before = p[name]
        p[name] = value
        -- Keys changed it: show how it stands now.
        if (name == "volume" or name == "mute" or name == "speed") and before ~= nil then
            wake()
        end
        draw()
    end)
end

-- A film watched to its end starts anew the next time.
mp.observe_property("eof-reached", "bool", function(_, ended)
    if ended == nil or not film() then return end
    mp.set_property_bool("save-position-on-quit", not ended)
    if ended then mp.command("delete-watch-later-config") end
end)

mp.observe_property("time-pos", "number", function(_, value)
    p["time-pos"] = value
    if visible() then draw() end
end)

mp.observe_property("osd-dimensions", "native", function(_, d)
    if not d or d.w == 0 then return end
    local scale = mp.get_property_number("display-hidpi-scale", 1)
    state.scale = scale > 0 and scale or 1
    state.w, state.h = d.w / state.scale, d.h / state.scale
    draw()
end)
mp.observe_property("display-hidpi-scale", "number", function(_, scale)
    local w, h = mp.get_osd_size()
    if not scale or scale <= 0 or not w or w == 0 then return end
    state.scale = scale
    state.w, state.h = w / scale, h / scale
    draw()
end)

mp.register_event("seek", function()
    if not state.drag then wake() end
end)

-- mpv's key for it does what the button does.
mp.add_key_binding("v", "niwoe-subtitles", toggle_subtitles)

mp.register_event("start-file", function()
    state.chosen = nil
    state.failed, state.menu = false, false
end)

mp.register_event("end-file", function(event)
    if event.reason == "error" then
        state.failed = true
        draw()
    end
end)

-- Behind a film black, else the ground of the shell's windows.
local function behind(moving)
    local r, g, b = o.ground:match("(%x%x)(%x%x)(%x%x)")
    mp.set_property("background-color", moving and "#000000" or "#" .. r .. g .. b)
end

mp.register_event("file-loaded", function()
    -- Ask now: the observer may still tell of the file before.
    p["track-list"] = mp.get_property_native("track-list")
    -- On for the film before: on for this one, whatever its number is there.
    if not film() then mp.set_property("sid", "no") end
    local all, on = subtitles()
    if on then
        state.subtitles, state.chosen = true, on.id
    elseif state.subtitles and #all > 0 then
        show_subtitles(best_subtitles(all).id)
    end
    local moving = film()
    -- An album plays on; a film does not start the next one by itself, and
    -- goes on later where it was left.
    mp.set_property("keep-open", moving and "always" or "yes")
    mp.set_property_bool("save-position-on-quit", moving)
    behind(moving)
    draw()
end)

behind(false)

-- The user chose other colours: the player waits for that and tells them.
local function follow()
    mp.command_native_async({
        name = "subprocess", playback_only = false, capture_stdout = true,
        args = { o.program, "--other-colors", o.colors },
    }, function(ok, said)
        if not ok or said.status ~= 0 or said.stdout == "" then return end
        local all = {}
        for name, color in said.stdout:gmatch("(%S+)=(%x+)\n") do
            o[name] = color
            all[#all + 1] = color
        end
        o.colors = table.concat(all)
        behind(film())
        draw()
        follow()
    end)
end
if o.program ~= "" then follow() end
