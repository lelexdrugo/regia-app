# The dailies' chat: its start by hand (`dailies start`, and the button of the settings) and its schedule.

dailies-start-launched = Dailies started: a chat opened in Orca ({ $session }).
dailies-start-no-session = no session given
dailies-start-held = Dailies not started: the chat opened at { $launched } has no closing file yet ({ $file }). Close it, or run `{ -product } dailies start --force`.
dailies-start-unavailable = Dailies not started: no chat opened. { $reason } (the dailies' chat opens only in Orca).
dailies-start-failed = Dailies: the launch fell after its effect, so the chat may exist already: look in Orca before trying again ({ $reason }).

# The settings' area of the dailies' chat.
settings-area-dailies = Dailies' chat
settings-dailies-lead = At the hour and on the days you choose, the controller opens a chat of the dailies in Orca, and it waits for you there. While a chat has no closing file, no other one opens.
settings-dailies-active = Open the chat by itself
settings-dailies-hour = Hour (this computer's time)
settings-dailies-days = Days
settings-dailies-day-0 = Monday
settings-dailies-day-1 = Tuesday
settings-dailies-day-2 = Wednesday
settings-dailies-day-3 = Thursday
settings-dailies-day-4 = Friday
settings-dailies-day-5 = Saturday
settings-dailies-day-6 = Sunday
settings-dailies-next-round = A running controller reads the change at its next round, without a restart. If today's chat has not opened yet and the new hour has passed, it opens at that round.
settings-dailies-save = Save
settings-dailies-saved = Saved: the controller reads it at its next round.
settings-dailies-save-failed = Not saved: { $reason }
settings-dailies-error = The dailies' chat does not read: { $reason }
settings-dailies-no-home = This app has no regia's home, so there is no schedule of the controller to change.
settings-dailies-missing = The regia's home has no configuration of the controller's scheduled operations.
settings-dailies-unreadable = The configuration of the scheduled operations does not read, so the app does not change it: { $reason }
settings-dailies-no-entry = The configuration of the scheduled operations has no entry for the dailies.
settings-dailies-now = Start the dailies now
settings-dailies-start = Open the dailies' chat now
settings-dailies-no-host = Orca is not on this machine: the button cannot open the chat, and today's chat stays to open in the brief.
settings-dailies-open = The chat opened on { $launched } is still open: its closing file { $file } is missing. Close it first: the button does not open a second one.
settings-dailies-launched = The chat is open in Orca.
settings-dailies-held = Nothing opened: the chat opened on { $launched } has no closing file yet ({ $file }).
settings-dailies-unavailable = Orca did not answer: no chat opened, and today's chat stays to open in the brief. ({ $reason })
settings-dailies-launch-failed = The launch fell after its effect, so the chat may exist already: look in Orca before trying again. ({ $reason })
settings-dailies-start-failed = The chat did not open: { $reason }
settings-dailies-uncommitted = { $file } has changes that are not committed: ask the regia for a checkpoint, or commit it yourself. The app does not commit it.
