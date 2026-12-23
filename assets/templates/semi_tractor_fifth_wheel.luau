-- template: Tractor unit: springs rated for the trailer's nose
-- slot: step
-- describe: For a tractor whose [[hitch]] is a fifth wheel under a semi-trailer. Every tick it rates both axle lines' springs for the load the coupled trailer's eye leaves on the pin (machine.pin_load), as if it stood at the pin; it costs nothing while the figures stay the same.
-- param: pin_x = 0 | the pin's x in the first body's frame
-- param: pin_y = 0.35 | the pin's y
-- param: pin_z = -1.25 | the pin's z (the [[hitch]]'s at)
--!strict

local pin = vector.create({{pin_x}}, {{pin_y}}, {{pin_z}})

function step(dt: number)
    machine.rate(machine.pin_load(), pin)
end
