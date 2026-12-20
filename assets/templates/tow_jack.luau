-- template: Towed machine: jack winds up once coupled
-- slot: step
-- describe: For a towed machine (a [tow_eye]) whose jack is a ram with pump = "hand" asked by an axis control on a panel at the crank. From the tick the machine is coupled the jack winds itself all the way up; a hand at the crank takes it over until the next coupling.
-- param: ram_name = jack_ram | the hand ram that moves the jack's leg
-- param: control_name = jack | the axis control at the crank
--!strict

local jack = machine.ram("{{ram_name}}")
local was = false
local winding = false

function step(dt: number)
    local coupled = machine.coupled()
    if coupled ~= was then winding = coupled end
    was = coupled
    if machine.lever("{{control_name}}") ~= 0 then winding = false end
    if winding then jack:ask(-1) end
end
