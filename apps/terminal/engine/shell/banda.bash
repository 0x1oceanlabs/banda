# Banda's shell integration for bash (#1833): the file a terminal's bash
# reads with `--rcfile`. `--rcfile` skips the system's bashrc as well as
# the Person's, so it reads both, as bash would with none: the system's
# where each kind of system keeps it, then `~/.bashrc`. Then it marks each
# prompt and command (OSC 133): A as the prompt starts, B where what is
# typed starts, C as a command runs (bash 4.4 and later: macOS's 3.2 has
# no PS0, so there only prompts are marked), D with its status as it
# ended.
for _banda_rc in /etc/bash.bashrc /etc/bash/bashrc /etc/bashrc; do
  if [[ -r $_banda_rc ]]; then
    builtin source "$_banda_rc"
    break
  fi
done
builtin unset _banda_rc
[[ -r ~/.bashrc ]] && builtin source ~/.bashrc

# Each keeps the last command's status for what reads it after.
_banda_status() {
  local status=$?
  builtin printf '\e]133;D;%s\a' "$status"
  return $status
}
_banda_marks() {
  local status=$?
  # A program that sets the prompt at each one draws it anew: the marks
  # go round it again.
  [[ ${PS1-} == *$'\e]133;B\a'* ]] || PS1=$'\[\e]133;A\a\]'"${PS1-}"$'\[\e]133;B\a\]'
  [[ ${PS0-} == *$'\e]133;C\a'* ]] || PS0=$'\e]133;C\a'"${PS0-}"
  return $status
}
if [[ $(builtin declare -p PROMPT_COMMAND 2>/dev/null) == "declare -a"* ]]; then
  PROMPT_COMMAND=(_banda_status ${PROMPT_COMMAND[@]+"${PROMPT_COMMAND[@]}"} _banda_marks)
else
  # A line each: the Person's may end in `;` already.
  PROMPT_COMMAND=_banda_status$'\n'"${PROMPT_COMMAND-}"$'\n'_banda_marks
fi
