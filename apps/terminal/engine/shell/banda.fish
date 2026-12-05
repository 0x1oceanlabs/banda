# Banda's shell integration for fish (#1833): a `vendor_conf.d` file in
# a data folder of Banda's own, which a terminal's fish finds first on
# XDG_DATA_DIRS. It puts the Person's XDG_DATA_DIRS back, then marks each
# prompt and command (OSC 133): A as the prompt starts, C as a command
# runs, D with its status as it ended.
if set -q BANDA_XDG_DATA_DIRS
    # A path list, so what it starts gets it joined by `:` again.
    set -gx --path XDG_DATA_DIRS (string split : -- $BANDA_XDG_DATA_DIRS)
    set -e BANDA_XDG_DATA_DIRS
else
    set -e XDG_DATA_DIRS
end

status is-interactive; or exit

function __banda_prompt --on-event fish_prompt
    printf '\e]133;A\a'
end
function __banda_preexec --on-event fish_preexec
    printf '\e]133;C\a'
end
function __banda_postexec --on-event fish_postexec
    printf '\e]133;D;%s\a' $status
end
