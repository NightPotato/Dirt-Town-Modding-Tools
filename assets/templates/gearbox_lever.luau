-- template: Manual gearbox: two press controls step the gear
-- slot: step
-- describe: A [[gear]] with ratios and a select, and a [[value]] feeding the select. Two press controls step the gear up and down; 0 is neutral. The README's manual box.
-- param: value_name = gear_lever | the [[value]] the gear's select reads
-- param: up_control = shift_up | the press control that shifts up
-- param: down_control = shift_down | the press control that shifts down
-- param: top_gear = 4 | the highest gear (the number of ratios of the gear row)
--!strict

local lever = machine.value("{{value_name}}")
local gear = 1

function step(dt: number)
    if machine.pressed("{{up_control}}") then gear = math.min(gear + 1, {{top_gear}}) end
    if machine.pressed("{{down_control}}") then gear = math.max(gear - 1, 0) end
    lever:set(gear)
end
