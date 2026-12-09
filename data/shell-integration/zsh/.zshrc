# Termust: shim de ZDOTDIR (.zshrc).
# Sourcea el rc del usuario con su ZDOTDIR, instala hooks y restaura ZDOTDIR.

__termust_orig_zdotdir="${TERMUST_ORIGINAL_ZDOTDIR:-$HOME}"
export ZDOTDIR="$__termust_orig_zdotdir"
if [ -f "$ZDOTDIR/.zshrc" ]; then
    . "$ZDOTDIR/.zshrc"
fi

autoload -Uz add-zsh-hook

__termust_osc7() {
    local p=${PWD}
    p=${p//$'\a'/}
    p=${p//$'\e'/}
    p=${p//\%/%25}
    printf '\033]7;file://%s%s\007' "${HOST:-localhost}" "$p"
}

__termust_clean() {
    local value=$1
    value=${value//$'\a'/}
    value=${value//$'\e'/}
    value=${value//$'\r'/}
    value=${value//$'\n'/}
    printf '%s' "$value"
}

__termust_prompt_marker=$'\033]133;B\007'

__termust_precmd() {
    local ec=$?
    printf '\033]133;D;%s\007' "$ec"
    __termust_osc7
    printf '\033]133;A\007'
    printf '\033]633;V;%s\007' "${KEYMAP:-main}"
    case "${PROMPT-}" in
        *"$__termust_prompt_marker"*) ;;
        *) PROMPT="${PROMPT-}%{${__termust_prompt_marker}%}" ;;
    esac
}

__termust_preexec() {
    # HIST_IGNORE_SPACE: no guardar en el historial lo que empieza con
    # espacio, pero 133;C debe emitirse siempre para que el estado del
    # prompt no quede en AtPrompt mientras corre el comando.
    if [[ ! -o hist_ignore_space || "$1" != [[:space:]]* ]]; then
        printf '\033]633;E;%s\007' "$(__termust_clean "$1")"
    fi
    printf '\033]133;C\007'
}

__termust_keymap() {
    printf '\033]633;V;%s\007' "${KEYMAP:-main}"
}

autoload -Uz +X add-zle-hook-widget 2>/dev/null
if (( $+functions[add-zle-hook-widget] )); then
    add-zle-hook-widget keymap-select __termust_keymap
else
    zle -N zle-keymap-select __termust_keymap
fi

add-zsh-hook precmd __termust_precmd
add-zsh-hook preexec __termust_preexec
printf '\033]133;A\007'

# El rc del usuario ya corrió con su ZDOTDIR; si lo cambió, se respeta.
unset __termust_orig_zdotdir TERMUST_ORIGINAL_ZDOTDIR TERMUST_SHIM_ZDOTDIR
