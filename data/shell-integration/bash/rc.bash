# Integración de Termust para bash (rc efímero).
# No modifica los dotfiles del usuario: se pasa con --rcfile.

if [ -f "$HOME/.bashrc" ]; then
    . "$HOME/.bashrc"
fi

__termust_osc7() {
    local host=${HOSTNAME:-localhost} p=${PWD}
    # Un nombre con BEL/ESC rompería el OSC; el '%' se codifica para que el
    # parser no lo confunda con percent-encoding.
    p=${p//$'\a'/}
    p=${p//$'\e'/}
    p=${p//\%/%25}
    printf '\033]7;file://%s%s\007' "$host" "$p"
}

__termust_clean() {
    local value=$1
    value=${value//$'\a'/}
    value=${value//$'\e'/}
    value=${value//$'\r'/}
    value=${value//$'\n'/}
    printf '%s' "$value"
}

__termust_marker=$'\033]133;B\007'

# PS0 se expande después de leer un comando y antes de ejecutarlo. En ese
# momento `history 1` ya contiene el comando actual, incluso si después se
# interrumpe con Ctrl+C.
__termust_last_hist=""

__termust_ps0() {
    local line num cmd
    line=$(HISTTIMEFORMAT= history 1 2>/dev/null)
    line=${line#"${line%%[![:space:]]*}"}
    num=${line%%[!0-9]*}
    cmd=${line#"$num"}
    cmd=${cmd#"${cmd%%[![:space:]]*}"}
    # HISTCONTROL=ignorespace/ignoredups deja la entrada anterior: no repetirla.
    if [ -n "$cmd" ] && [ "$num" != "$__termust_last_hist" ]; then
        __termust_last_hist=$num
        printf '\033]633;E;%s\007\033]133;C\007' "$(__termust_clean "$cmd")"
    fi
}

__termust_precmd() {
    local ec=$?
    printf '\033]133;D;%s\007' "$ec"
    __termust_osc7
    printf '\033]133;A\007'
    case "$PS1" in
        *"$__termust_marker"*) ;;
        *) PS1="${PS1}\[${__termust_marker}\]" ;;
    esac
    return "$ec"
}

case "${PROMPT_COMMAND-}" in
    *__termust_precmd*) ;;
    *) PROMPT_COMMAND="__termust_precmd${PROMPT_COMMAND:+; $PROMPT_COMMAND}" ;;
esac

PS0="${PS0-}"'$(__termust_ps0)'
printf '\033]133;A\007'
