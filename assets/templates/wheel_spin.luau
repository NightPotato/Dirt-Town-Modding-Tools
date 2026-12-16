-- template: Wheel spin
-- slot: render
-- describe: Rolls two wheel parts with the machine's speed (the render script of a truck whose model carries its wheels on two tag parts).
-- param: left_part = tag_wheel_l | the model part of the left wheel
-- param: right_part = tag_wheel_r | the model part of the right wheel
-- tune: tag_radius = 0.5 0.1 2 | the wheel radius, metres
-- tune: tag_spin = 1 0 4 | how fast the drawn wheels turn against the road (1 follows the ground)
--!strict

local left = machine.part("{{left_part}}")
local right = machine.part("{{right_part}}")

-- Kept between ticks: the wheels' angle in degrees.
local spin = 0

function render(dt: number)
    local radius = math.max(0.1, tune.tag_radius)
    spin = (spin + math.deg(machine.forward_speed() * dt / radius) * tune.tag_spin) % 360
    left:turn(spin)
    right:turn(spin)
end
