-- template: Attachment: say when the carrier's engine starts
-- slot: step
-- describe: For an attachment or a coupler's tool. While a bracket or coupler pins it, its step script runs on the carrier's game and machine.running() is the carrier's engine, so it can tell the carrier's driver when it is ready. A starting point for anything an attachment does by itself.
-- param: ready_message = Tool ready | what the driver is told
-- param: off_message = Engine off | what the driver is told when the engine stops
--!strict

local was = false

function step(dt: number)
    local running = machine.running()
    -- one line a second at most reaches the driver, and a message over 64 bytes is cut
    if running and not was then machine.toast("{{ready_message}}") end
    if was and not running then machine.toast("{{off_message}}") end
    was = running
end
