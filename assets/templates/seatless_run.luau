-- template: Seatless machine: shaft, belt and intake
-- slot: step
-- describe: For a machine with no seat (the wheeled crusher is the example): spins a [[value]] up while its engine runs and down when it stops, and runs a [[belt]] and an [[intake]] at that share. It needs the rows it names; take the intake lines out if there is none.
-- param: value_name = shaft | the [[value]] that follows the engine
-- param: belt_name = main | the [[belt]] to run
-- param: intake_name = chamber | the [[intake]] that lays material on the belt
-- tune: spin_up_s = 3 0.5 20 | seconds from stopped to full run
-- tune: spin_down_s = 5 0.5 30 | seconds from full run to stopped
--!strict

local shaft = machine.value("{{value_name}}")
local belt = machine.belt("{{belt_name}}")
local intake = machine.intake("{{intake_name}}")

-- Kept between ticks only in this script: what must last (a save, another player's game) is the value itself.
local share = 0

function start(how: string)
    -- a loaded or taken-over machine goes on from the value it had; anything else starts at rest
    if how == "load" or how == "taken" then share = shaft:get() end
    shaft:set(share)
end

function step(dt: number)
    local target = if machine.running() then 1 else 0
    local seconds = if target > share then tune.spin_up_s else tune.spin_down_s
    local move = dt / math.max(0.1, seconds)
    if share < target then share = math.min(target, share + move) else share = math.max(target, share - move) end
    shaft:set(share)
    -- a belt and an intake only work at the share the script gives them, engine or no engine
    belt:run(share)
    intake:run(share)
end
