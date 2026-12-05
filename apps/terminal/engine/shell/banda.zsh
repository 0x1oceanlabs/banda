# Banda's shell integration for zsh (#1833): written as `.zshenv` in a
# ZDOTDIR of Banda's own, which a terminal's zsh starts with. It puts the
# Person's ZDOTDIR back first, so the rest of their files read as ever,
# reads their `.zshenv`, then marks each prompt and command (OSC 133):
# A as the prompt starts, B where what is typed starts, C as a command
# runs, D with its status as it ended.
if (( ${+BANDA_ZDOTDIR} )); then
  ZDOTDIR=$BANDA_ZDOTDIR
  unset BANDA_ZDOTDIR
else
  unset ZDOTDIR
fi
[[ -r ${ZDOTDIR:-$HOME}/.zshenv ]] && builtin source -- ${ZDOTDIR:-$HOME}/.zshenv

if [[ -o interactive ]]; then
  # The first hook: the command's end, and the prompt's start.
  _banda_precmd() {
    local banda_status=$?
    (( ${+_banda_ran} )) && builtin printf '\e]133;D;%s\a' $banda_status
    unset _banda_ran
    builtin printf '\e]133;A\a'
    # The last hook marks where what is typed starts.
    precmd_functions=(${precmd_functions:#_banda_prompted} _banda_prompted)
    # The next hook, as the Person's own, reads the command's status.
    return $banda_status
  }
  # The last hook: a theme draws its prompt anew in its own hook, so B
  # goes at its end again after it.
  _banda_prompted() {
    local banda_status=$?
    [[ $PS1 == *$'\e]133;B\a'* ]] || PS1=$PS1$'%{\e]133;B\a%}'
    return $banda_status
  }
  _banda_preexec() {
    _banda_ran=1
    builtin printf '\e]133;C\a'
  }
  builtin autoload -Uz add-zsh-hook
  add-zsh-hook precmd _banda_precmd
  add-zsh-hook preexec _banda_preexec
fi
