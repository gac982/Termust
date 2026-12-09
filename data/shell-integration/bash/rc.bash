# Integración de Termust para bash (rc efímero).
# No modifica los dotfiles del usuario: se pasa con --rcfile.

if [ -f /etc/bash.bashrc ]; then
    . /etc/bash.bashrc
fi
if [ -n "${HOME-}" ] && [ -f "$HOME/.bashrc" ]; then
    . "$HOME/.bashrc"
fi

__termust_osc7() {
    local host=${HOSTNAME:-localhost} p=${PWD-}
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

# `history 1` devuelve el último comando con su número. Se usa desde
# __termust_precmd (shell principal) para recordar el número previo, y desde
# PS0 (subshell) para detectar si el comando actual se agregó al historial.
__termust_hist_entry() {
    local line
    line=$(HISTTIMEFORMAT= history 1 2>/dev/null)
    line=${line#"${line%%[![:space:]]*}"}
    __termust_num=${line%%[!0-9]*}
    __termust_cmd=${line#"$__termust_num"}
    __termust_cmd=${__termust_cmd#"${__termust_cmd%%[![:space:]]*}"}
}

__termust_last_hist=""

__termust_ps0() {
    local __termust_num="" __termust_cmd=""
    __termust_hist_entry
    # HISTCONTROL=ignorespace/ignoredups deja la entrada anterior: no repetir
    # el payload, pero 133;C se emite siempre.
    if [ -n "$__termust_cmd" ] && [ "$__termust_num" != "${__termust_last_hist-}" ]; then
        printf '\033]633;E;%s\007' "$(__termust_clean "$__termust_cmd")"
    fi
    printf '\033]133;C\007'
}

__termust_precmd() {
    local ec=$? __termust_num="" __termust_cmd=""
    printf '\033]133;D;%s\007' "$ec"
    __termust_hist_entry
    __termust_last_hist=$__termust_num
    __termust_osc7
    printf '\033]133;A\007'
    case "${PS1-}" in
        *"$__termust_marker"*) ;;
        *) PS1="${PS1-}\[${__termust_marker}\]" ;;
    esac
    return "$ec"
}

# PROMPT_COMMAND puede ser array (Bash 5.1+) o cadena; instalar una sola vez.
if [[ "$(declare -p PROMPT_COMMAND 2>/dev/null)" == "declare -a"* ]]; then
    case " ${PROMPT_COMMAND[*]} " in
        *" __termust_precmd "*) ;;
        *) PROMPT_COMMAND=(__termust_precmd "${PROMPT_COMMAND[@]}") ;;
    esac
else
    case "${PROMPT_COMMAND-}" in
        *__termust_precmd*) ;;
        *) PROMPT_COMMAND="__termust_precmd${PROMPT_COMMAND:+; $PROMPT_COMMAND}" ;;
    esac
fi

case "${PS0-}" in
    *'$(__termust_ps0)'*) ;;
    *) PS0="${PS0-}"'$(__termust_ps0)' ;;
esac
printf '\033]133;A\007'
