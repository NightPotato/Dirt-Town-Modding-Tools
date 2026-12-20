-- template: Ram at its stop
-- slot: step
-- describe: Shows a short message while a ram is held against either of its stops (a starting point for limit warnings).
-- param: ram_name = lift_ram | the ram to watch
-- param: message = Lift at its stop | the message
-- tune: edge = 0.02 0 0.2 | how close to a stop counts, as a share of the stroke
local ram = machine.ram("{{ram_name}}")
local lo, hi = ram:range()
local shown = false

function step(dt: number)
    local v = ram:stroke()
    local near = v <= lo + (hi - lo) * tune.edge or v >= hi - (hi - lo) * tune.edge
    if near and not shown then machine.toast("{{message}}") end
    shown = near
end
