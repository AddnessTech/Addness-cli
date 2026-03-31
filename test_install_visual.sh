#!/bin/sh
# ╔══════════════════════════════════════════════════╗
# ║  Addness CLI — Ultimate Installation Experience  ║
# ║  Usage: sh test_install_visual.sh                ║
# ╚══════════════════════════════════════════════════╝
set -e

COLS=$(tput cols 2>/dev/null || echo 80)
ROWS=$(tput lines 2>/dev/null || echo 24)

# ── Colors ──
R='\033[0m'
BOLD='\033[1m'
DIM='\033[2m'
BOLD_GREEN='\033[1;32m'
BOLD_CYAN='\033[1;36m'
BOLD_WHITE='\033[1;37m'
BOLD_BLUE='\033[1;34m'
BG_BRAND='\033[48;5;27m'

# ── Cursor ──
goto() { printf '\033[%d;%dH' "$1" "$2"; }
hide_cursor() { printf '\033[?25l'; }
show_cursor() { printf '\033[?25h'; }
cls() { printf '\033[2J\033[H'; }
clear_line() { printf '\033[2K'; }

trap 'show_cursor; printf "${R}"; cls' EXIT INT TERM

typewrite() {
    _t="$1"; _d="${2:-0.03}"; _i=0
    while [ "$_i" -lt "${#_t}" ]; do
        printf '%s' "$(printf '%s' "$_t" | cut -c$((_i+1)))"
        sleep "$_d"; _i=$((_i+1))
    done
}

# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
# PHASE 1 — BOOT SEQUENCE
# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
boot_sequence() {
    cls; hide_cursor
    G='\033[38;5;34m'; GB='\033[1;38;5;46m'; GD='\033[38;5;22m'; GM='\033[38;5;28m'

    goto 2 6; printf "${GD}"; typewrite "┌──────────────────────────────────────────────────┐" 0.004; printf "${R}"
    goto 3 6; printf "${GD}│${R}  ${GB}"; typewrite "Addness CLI Installer" 0.018; printf "${R}  ${GD}                            │${R}"
    goto 4 6; printf "${GD}│${R}  ${GM}v0.1.0${R}${GD}                                            │${R}"
    goto 5 6; printf "${GD}"; typewrite "└──────────────────────────────────────────────────┘" 0.004; printf "${R}"
    sleep 0.25

    _row=7
    for _msg in \
        "[INIT] Loading core modules" \
        "[CONN] Resolving api.addness.app" \
        "[AUTH] Verifying package integrity" \
        "[SCAN] Environment compatibility" \
        "[SYNC] Fetching release metadata"; do
        goto "$_row" 6
        printf "${G}"; typewrite "$_msg" 0.01; printf "${R} "
        _d=0; while [ "$_d" -lt 3 ]; do printf "${GB}.${R}"; sleep 0.12; _d=$((_d+1)); done
        printf " ${GB}✓${R}"
        sleep 0.06
        _row=$((_row+1))
    done

    # Gradient progress bar
    goto 13 6; printf "${G}[BOOT] Initializing ${GD}[${R}"
    _b=0
    while [ "$_b" -lt 40 ]; do
        case $((_b / 8)) in
            0) printf "\033[38;5;22m█" ;; 1) printf "\033[38;5;28m█" ;;
            2) printf "\033[38;5;34m█" ;; 3) printf "\033[38;5;40m█" ;;
            *) printf "\033[38;5;46m█" ;;
        esac
        sleep 0.01; _b=$((_b+1))
    done
    printf "${GD}]${R} ${GB}100%%${R}"
    sleep 0.15

    goto 15 6; printf "${GB}${BOLD}>>> ALL SYSTEMS GO${R}"
    sleep 0.3
}

# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
# PHASE 2 — GLITCH TRANSITION + BLUE WIPE
# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
glitch_transition() {
    hide_cursor
    NG="▓▒░█▀▄╗╚╔║╬▓▒░█▀▄╗╚╔║╬▓▒░█▀▄╗╚╔║╬▓▒░█▀▄╗╚╔║╬▓▒░█▀▄╗╚╔║╬▓▒░█▀▄╗╚╔║╬▓▒░█▀▄╗╚╔║╬▓▒░"
    # 3 glitch frames
    _f=0
    while [ "$_f" -lt 3 ]; do
        _gr=$(( 2 + _f ))
        while [ "$_gr" -le "$ROWS" ]; do
            goto "$_gr" 1; printf "\033[38;5;$(( 34 + _f * 4 ))m%s${R}" "$NG"
            _gr=$((_gr + 3))
        done
        sleep 0.035
        _f=$((_f+1))
    done
    # Flash
    printf "\033[?5h"; sleep 0.05; printf "\033[?5l"
    sleep 0.1
}

blue_wipe() {
    mid=$((ROWS / 2))
    _w=0
    while [ "$_w" -le "$((ROWS / 2 + 1))" ]; do
        top=$((mid - _w)); bot=$((mid + _w + 1))
        [ "$top" -ge 1 ] && { goto "$top" 1; printf "${BG_BRAND}%*s${R}" "$COLS" ""; }
        [ "$bot" -le "$ROWS" ] && { goto "$bot" 1; printf "${BG_BRAND}%*s${R}" "$COLS" ""; }
        sleep 0.01; _w=$((_w+1))
    done
    sleep 0.15
}

# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
# PHASE 3 — LOGO REVEAL
# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
# The Addness logo — thick swoosh leaf with eye opening
# and thin diagonal crossing through the upper-right
# Faithful to the actual 123.png logo shape
logo_reveal() {
    S="\033[48;5;27m\033[1;37m"            # White on brand-blue
    SCAN="\033[48;5;231m\033[38;5;27m"     # Scan beam (white bg)
    BRIGHT="\033[48;5;33m\033[1;97m"       # Pulse bright
    SPARK="\033[48;5;27m\033[1;38;5;231m"  # Sparkle on blue
    BE=72  # Box right edge column

    sr=3; col=8

    # Logo lines: thick curve on left, eye opening, thin line upper-right
    set -- \
        "" \
        "                                                      █" \
        "                                                    ██" \
        "                                                  ██" \
        "                       ▄▄████████████▄       ▄▄██" \
        "                  ▄████▀▀         ▀▀████████▀▀" \
        "             ▄████▀▀           ▄▄██████▀▀" \
        "         ▄█████▀            ▄▄██████▀▀" \
        "       ███████▀          ▄██████▀▀" \
        "     ████████▀        ▄█████▀▀" \
        "     █████████▄    ▄████▀▀" \
        "      ▀██████████████▀" \
        "        ▀▀▀█████▀▀" \
        ""

    # Scan in with trailing sparkle
    _r=$sr
    for _line in "$@"; do
        goto "$_r" "$col"
        printf "${SCAN} %s\033[${BE}G ${R}" "$_line"
        sleep 0.012
        goto "$_r" "$col"
        printf "${S} %s\033[${BE}G ${R}" "$_line"
        # Trailing sparkle at right edge
        goto "$_r" $((BE - 3))
        printf "${SPARK}✦${R}"
        sleep 0.02
        goto "$_r" $((BE - 3))
        printf "${S} ${R}"
        _r=$((_r+1))
    done
    sleep 0.2

    # Pulse ×3 with increasing brightness
    _p=0
    while [ "$_p" -lt 3 ]; do
        _r=$sr
        for _line in "$@"; do
            goto "$_r" "$col"; printf "${BRIGHT} %s\033[${BE}G ${R}" "$_line"; _r=$((_r+1))
        done; sleep 0.07
        _r=$sr
        for _line in "$@"; do
            goto "$_r" "$col"; printf "${S} %s\033[${BE}G ${R}" "$_line"; _r=$((_r+1))
        done; sleep 0.09
        _p=$((_p+1))
    done
    sleep 0.5
}

# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
# PHASE 4 — BANNER (dissolve reveal + color wave)
# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
show_banner() {
    cls; hide_cursor

    C1='\033[38;5;27m'; C2='\033[38;5;33m'; C3='\033[38;5;39m'
    C4='\033[38;5;45m'; C5='\033[38;5;51m'; C6='\033[38;5;87m'
    NOISE='\033[38;5;240m'
    N="▓▒░▓▒░▓▒░▓▒░▓▒░▓▒░▓▒░▓▒░▓▒░▓▒░▓▒░▓▒░▓▒░▓▒░▓▒░▓▒░▓▒░▓▒░▓▒░▓▒░▓▒░▓▒░▓▒"

    dissolve() {
        goto "$1" 1; clear_line; printf "${NOISE}%s${R}" "$N"; sleep 0.025
        goto "$1" 1; clear_line; shift; printf "%b" "$*"
    }

    dissolve 2  "${BOLD}${C1}    ██╗     ███████╗████████╗ ██╗ ███████╗${R}"
    dissolve 3  "${BOLD}${C1}    ██║     ██╔════╝╚══██╔══╝ ██║ ██╔════╝${R}"
    dissolve 4  "${BOLD}${C2}    ██║     █████╗     ██║    ████╗███████╗${R}"
    dissolve 5  "${BOLD}${C2}    ██║     ██╔══╝     ██║    ╚██╔╝╚════██║${R}"
    dissolve 6  "${BOLD}${C3}    ███████╗███████╗   ██║     ██║ ███████║${R}"
    dissolve 7  "${BOLD}${C3}    ╚══════╝╚══════╝   ╚═╝     ╚═╝ ╚══════╝${R}"
    sleep 0.06

    dissolve 9  "${BOLD}${C3}     █████╗ ██████╗ ██████╗ ███╗   ██╗███████╗███████╗███████╗${R}"
    dissolve 10 "${BOLD}${C4}    ██╔══██╗██╔══██╗██╔══██╗████╗  ██║██╔════╝██╔════╝██╔════╝${R}"
    dissolve 11 "${BOLD}${C4}    ███████║██║  ██║██║  ██║██╔██╗ ██║█████╗  ███████╗███████╗${R}"
    dissolve 12 "${BOLD}${C5}    ██╔══██║██║  ██║██║  ██║██║╚██╗██║██╔══╝  ╚════██║╚════██║${R}"
    dissolve 13 "${BOLD}${C5}    ██║  ██║██████╔╝██████╔╝██║ ╚████║███████╗███████║███████║${R}"
    dissolve 14 "${BOLD}${C6}    ╚═╝  ╚═╝╚═════╝ ╚═════╝ ╚═╝  ╚═══╝╚══════╝╚══════╝╚══════╝${R}"
    sleep 0.06

    dissolve 16 "${BOLD}${C5}              ██╗████████╗██╗${R}"
    dissolve 17 "${BOLD}${C5}              ██║╚══██╔══╝██║${R}"
    dissolve 18 "${BOLD}${C6}              ██║   ██║   ██║${R}"
    dissolve 19 "${BOLD}${C6}              ██║   ██║   ╚═╝${R}"
    dissolve 20 "${BOLD}${C6}              ██║   ██║   ██╗${R}"
    dissolve 21 "${BOLD}${C6}              ╚═╝   ╚═╝   ╚═╝${R}"
    sleep 0.2

    # ── Color wave: sweep a bright highlight across the banner ──
    _cw=0
    while [ "$_cw" -lt 65 ]; do
        _wr=2
        while [ "$_wr" -le 21 ]; do
            goto "$_wr" $((_cw + 4))
            printf "\033[1;38;5;231m \033[1D"  # bright white char, move back
            _wr=$((_wr + 1))
        done
        sleep 0.006
        _cw=$((_cw + 2))
    done
    # Redraw banner at original colors (the wave "passed through")
    goto 2 1;  clear_line; printf "%b" "${BOLD}${C1}    ██╗     ███████╗████████╗ ██╗ ███████╗${R}"
    goto 3 1;  clear_line; printf "%b" "${BOLD}${C1}    ██║     ██╔════╝╚══██╔══╝ ██║ ██╔════╝${R}"
    goto 4 1;  clear_line; printf "%b" "${BOLD}${C2}    ██║     █████╗     ██║    ████╗███████╗${R}"
    goto 5 1;  clear_line; printf "%b" "${BOLD}${C2}    ██║     ██╔══╝     ██║    ╚██╔╝╚════██║${R}"
    goto 6 1;  clear_line; printf "%b" "${BOLD}${C3}    ███████╗███████╗   ██║     ██║ ███████║${R}"
    goto 7 1;  clear_line; printf "%b" "${BOLD}${C3}    ╚══════╝╚══════╝   ╚═╝     ╚═╝ ╚══════╝${R}"
    goto 9 1;  clear_line; printf "%b" "${BOLD}${C3}     █████╗ ██████╗ ██████╗ ███╗   ██╗███████╗███████╗███████╗${R}"
    goto 10 1; clear_line; printf "%b" "${BOLD}${C4}    ██╔══██╗██╔══██╗██╔══██╗████╗  ██║██╔════╝██╔════╝██╔════╝${R}"
    goto 11 1; clear_line; printf "%b" "${BOLD}${C4}    ███████║██║  ██║██║  ██║██╔██╗ ██║█████╗  ███████╗███████╗${R}"
    goto 12 1; clear_line; printf "%b" "${BOLD}${C5}    ██╔══██║██║  ██║██║  ██║██║╚██╗██║██╔══╝  ╚════██║╚════██║${R}"
    goto 13 1; clear_line; printf "%b" "${BOLD}${C5}    ██║  ██║██████╔╝██████╔╝██║ ╚████║███████╗███████║███████║${R}"
    goto 14 1; clear_line; printf "%b" "${BOLD}${C6}    ╚═╝  ╚═╝╚═════╝ ╚═════╝ ╚═╝  ╚═══╝╚══════╝╚══════╝╚══════╝${R}"
    goto 16 1; clear_line; printf "%b" "${BOLD}${C5}              ██╗████████╗██╗${R}"
    goto 17 1; clear_line; printf "%b" "${BOLD}${C5}              ██║╚══██╔══╝██║${R}"
    goto 18 1; clear_line; printf "%b" "${BOLD}${C6}              ██║   ██║   ██║${R}"
    goto 19 1; clear_line; printf "%b" "${BOLD}${C6}              ██║   ██║   ╚═╝${R}"
    goto 20 1; clear_line; printf "%b" "${BOLD}${C6}              ██║   ██║   ██╗${R}"
    goto 21 1; clear_line; printf "%b" "${BOLD}${C6}              ╚═╝   ╚═╝   ╚═╝${R}"

    sleep 0.2

    goto 23 4; printf "${DIM}"
    typewrite "The CLI for Addness — manage your goals from the terminal" 0.018
    printf "${R}"
    sleep 0.7
}

# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
# PHASE 5 — INSTALL SIMULATION
# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
fake_install() {
    cls; hide_cursor

    goto 2 4; printf "${BOLD_WHITE}Installing Addness CLI${R}"
    goto 3 4; printf "${DIM}━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━${R}"

    spin_step() {
        _sr=$1; _msg="$2"; _dur=$3
        _frames="⠋ ⠙ ⠹ ⠸ ⠼ ⠴ ⠦ ⠧ ⠇ ⠏"
        _f=0; _total=$((_dur * 12))
        while [ "$_f" -lt "$_total" ]; do
            _idx=$((_f % 10 + 1))
            _frame=$(echo "$_frames" | cut -d' ' -f"$_idx")
            goto "$_sr" 4; printf "${BOLD_CYAN}%s${R} %s" "$_frame" "$_msg"
            sleep 0.08; _f=$((_f+1))
        done
        goto "$_sr" 4; clear_line; printf "  ${BOLD_GREEN}✓${R} %s" "$_msg"
    }

    spin_step 5 "Detecting platform... aarch64-apple-darwin" 1
    spin_step 6 "Fetching latest release..." 1

    goto 7 4; printf "  ${BOLD_CYAN}⠋${R} Downloading addness-v0.1.0.tar.gz"

    # ── Gradient progress bar ──
    goto 9 6; printf "${DIM}[${R}"
    _b=0
    while [ "$_b" -lt 50 ]; do
        case $((_b / 10)) in
            0) printf "\033[38;5;196m█" ;;
            1) printf "\033[38;5;208m█" ;;
            2) printf "\033[38;5;226m█" ;;
            3) printf "\033[38;5;118m█" ;;
            *) printf "\033[38;5;46m█"  ;;
        esac
        goto 9 58; printf "${R}${DIM}]${R} ${BOLD_WHITE}%3d%%${R}" $((_b * 100 / 50))
        sleep 0.02; _b=$((_b+1))
    done
    goto 7 4; clear_line; printf "  ${BOLD_GREEN}✓${R} Downloaded addness-v0.1.0.tar.gz"

    spin_step 11 "Extracting binary..." 1
    spin_step 12 "Installing to /usr/local/bin/addness" 1
    spin_step 13 "Setting permissions..." 1

    sleep 0.2

    goto 15 4; printf "  ${BOLD_GREEN}━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━${R}"
    goto 16 4; printf "  ${BOLD_GREEN}✓${R} ${BOLD_WHITE}addness${R} ${DIM}v0.1.0${R} installed successfully"
    goto 17 4; printf "  ${DIM}Location: /usr/local/bin/addness${R}"
    sleep 0.4

    printf "\033[?5h"; sleep 0.04; printf "\033[?5l"
    sleep 0.4
}

# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
# PHASE 6 — FIREWORKS
# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
firework() {
    _cy=$1; _cx=$2; _color="$3"

    # Rising trail
    _tr=$((ROWS - 1))
    while [ "$_tr" -gt "$_cy" ]; do
        goto "$_tr" "$_cx"; printf "${DIM}${_color}│${R}"
        sleep 0.012
        goto "$_tr" "$_cx"; printf " "
        _tr=$((_tr-1))
    done

    # Frame 1 — core
    goto "$_cy" "$_cx"; printf "${_color}✦${R}"
    goto $((_cy-1)) "$_cx"; printf "${_color}│${R}"
    goto $((_cy+1)) "$_cx"; printf "${_color}│${R}"
    goto "$_cy" $((_cx-2)); printf "${_color}──${R}"
    goto "$_cy" $((_cx+1)); printf "${_color}──${R}"
    goto $((_cy-1)) $((_cx-1)); printf "${_color}╲${R}"
    goto $((_cy-1)) $((_cx+1)); printf "${_color}╱${R}"
    goto $((_cy+1)) $((_cx-1)); printf "${_color}╱${R}"
    goto $((_cy+1)) $((_cx+1)); printf "${_color}╲${R}"
    sleep 0.06

    # Frame 2 — expand
    goto $((_cy-2)) "$_cx"; printf "${_color}│${R}"
    goto $((_cy+2)) "$_cx"; printf "${_color}│${R}"
    goto "$_cy" $((_cx-4)); printf "${_color}──${R}"
    goto "$_cy" $((_cx+3)); printf "${_color}──${R}"
    goto $((_cy-2)) $((_cx-2)); printf "${_color}✧${R}"
    goto $((_cy-2)) $((_cx+2)); printf "${_color}✧${R}"
    goto $((_cy+2)) $((_cx-2)); printf "${_color}✧${R}"
    goto $((_cy+2)) $((_cx+2)); printf "${_color}✧${R}"
    sleep 0.07

    # Frame 3 — outer ring + sparkles
    goto $((_cy-3)) $((_cx-1)); printf "${_color}·${R}"
    goto $((_cy-3)) $((_cx+1)); printf "${_color}·${R}"
    goto $((_cy+3)) $((_cx-1)); printf "${_color}·${R}"
    goto $((_cy+3)) $((_cx+1)); printf "${_color}·${R}"
    goto $((_cy-1)) $((_cx-5)); printf "${_color}*${R}"
    goto $((_cy-1)) $((_cx+5)); printf "${_color}*${R}"
    goto $((_cy+1)) $((_cx-5)); printf "${_color}*${R}"
    goto $((_cy+1)) $((_cx+5)); printf "${_color}*${R}"
    goto $((_cy-3)) "$_cx"; printf "${_color}✦${R}"
    goto $((_cy+3)) "$_cx"; printf "${_color}✦${R}"
    goto "$_cy" $((_cx-5)); printf "${_color}✦${R}"
    goto "$_cy" $((_cx+5)); printf "${_color}✦${R}"
    sleep 0.1

    # Frame 4 — fade to dots
    goto $((_cy-3)) $((_cx-1)); printf "${DIM}${_color}.${R}"
    goto $((_cy-3)) $((_cx+1)); printf "${DIM}${_color}.${R}"
    goto $((_cy+3)) $((_cx-1)); printf "${DIM}${_color}.${R}"
    goto $((_cy+3)) $((_cx+1)); printf "${DIM}${_color}.${R}"
    goto $((_cy-1)) $((_cx-5)); printf "${DIM}${_color}.${R}"
    goto $((_cy-1)) $((_cx+5)); printf "${DIM}${_color}.${R}"
    goto $((_cy+1)) $((_cx-5)); printf "${DIM}${_color}.${R}"
    goto $((_cy+1)) $((_cx+5)); printf "${DIM}${_color}.${R}"
    goto "$_cy" "$_cx"; printf "${DIM}${_color}·${R}"
    sleep 0.12
}

fireworks_show() {
    cls; hide_cursor
    firework 7  15 '\033[1;38;5;196m'   # Red
    firework 5  40 '\033[1;38;5;226m'   # Gold
    firework 8  60 '\033[1;38;5;51m'    # Cyan
    firework 6  25 '\033[1;38;5;201m'   # Magenta
    firework 5  50 '\033[1;38;5;46m'    # Green
    firework 7  35 '\033[1;38;5;208m'   # Orange
    sleep 0.2
}

# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
# PHASE 7 — CONFETTI BURST
# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
confetti_burst() {
    _cf=0
    while [ "$_cf" -lt 30 ]; do
        _ci=0
        while [ "$_ci" -lt 5 ]; do
            _cr=$(( (_cf * 3 + _ci * 7 + 5) % (ROWS - 2) + 1 ))
            _cc=$(( (_cf * 17 + _ci * 23 + 11) % (COLS - 4) + 2 ))
            case $(( (_ci + _cf) % 7 )) in
                0) _clr="196" ;; 1) _clr="208" ;; 2) _clr="226" ;;
                3) _clr="46"  ;; 4) _clr="51"  ;; 5) _clr="201" ;;
                *) _clr="87"  ;;
            esac
            case $(( (_ci * 3 + _cf * 2) % 6 )) in
                0) _ch="✦" ;; 1) _ch="✧" ;; 2) _ch="●" ;;
                3) _ch="★" ;; 4) _ch="◆" ;; *) _ch="♦" ;;
            esac
            goto "$_cr" "$_cc"; printf "\033[1;38;5;%dm%s${R}" "$_clr" "$_ch"
            _ci=$((_ci+1))
        done
        sleep 0.04
        _cf=$((_cf+1))
    done
}

# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
# PHASE 8 — RAINBOW FINALE
# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
rainbow_finale() {
    cls; hide_cursor

    text="Let's Addness it!"
    len=${#text}

    # Pre-split chars
    _chars=""; _ci=0
    while [ "$_ci" -lt "$len" ]; do
        _chars="${_chars}$(printf '%s' "$text" | cut -c$((_ci+1)))|"
        _ci=$((_ci+1))
    done

    _row=$((ROWS / 2))
    _col=$(( (COLS - len) / 2 ))

    # Build box borders
    _top="╔"; _bot="╚"; _bi=0
    while [ "$_bi" -lt $((len + 6)) ]; do
        _top="${_top}═"; _bot="${_bot}═"; _bi=$((_bi+1))
    done
    _top="${_top}╗"; _bot="${_bot}╝"

    # Draw box with animation
    goto $((_row - 2)) $((_col - 4))
    typewrite "$_top" 0.008
    goto $((_row + 2)) $((_col - 4))
    typewrite "$_bot" 0.008
    # Side bars
    goto $((_row - 1)) $((_col - 4)); printf "║%*s║" $((len + 6)) ""
    goto "$_row" $((_col - 4)); printf "║%*s║" $((len + 6)) ""
    goto $((_row + 1)) $((_col - 4)); printf "║%*s║" $((len + 6)) ""

    sleep 0.15

    # ── RAINBOW WAVE — 50 frames ──
    _f=0
    while [ "$_f" -lt 50 ]; do
        goto "$_row" $((_col - 1))

        _rest="$_chars"; _ci=0
        while [ -n "$_rest" ]; do
            _ch="${_rest%%|*}"; _rest="${_rest#*|}"
            [ -z "$_ch" ] && [ -z "$_rest" ] && break
            case $(( (_ci + _f) % 7 )) in
                0) printf "\033[1;38;5;196m%s" "$_ch" ;;
                1) printf "\033[1;38;5;208m%s" "$_ch" ;;
                2) printf "\033[1;38;5;226m%s" "$_ch" ;;
                3) printf "\033[1;38;5;46m%s"  "$_ch" ;;
                4) printf "\033[1;38;5;51m%s"  "$_ch" ;;
                5) printf "\033[1;38;5;21m%s"  "$_ch" ;;
                6) printf "\033[1;38;5;201m%s" "$_ch" ;;
            esac
            _ci=$((_ci+1))
        done
        printf "${R}"

        # Sparkles around the box (rotating positions)
        _sp_chars="✦ ✧ * · ✦ ✧ * ·"
        _sp_c=$(echo "$_sp_chars" | cut -d' ' -f$((_f % 8 + 1)))
        case $((_f % 4)) in
            0) goto $((_row - 2)) $((_col - 6));     printf "\033[1;38;5;226m%s${R}" "$_sp_c"
               goto $((_row + 2)) $((_col + len + 4)); printf "\033[1;38;5;51m%s${R}" "$_sp_c" ;;
            1) goto $((_row - 2)) $((_col + len + 4)); printf "\033[1;38;5;196m%s${R}" "$_sp_c"
               goto $((_row + 2)) $((_col - 6));     printf "\033[1;38;5;46m%s${R}" "$_sp_c" ;;
            2) goto $((_row - 1)) $((_col - 6));     printf "\033[1;38;5;208m%s${R}" "$_sp_c"
               goto $((_row + 1)) $((_col + len + 4)); printf "\033[1;38;5;201m%s${R}" "$_sp_c" ;;
            3) goto $((_row + 1)) $((_col - 6));     printf "\033[1;38;5;87m%s${R}" "$_sp_c"
               goto $((_row - 1)) $((_col + len + 4)); printf "\033[1;38;5;226m%s${R}" "$_sp_c" ;;
        esac

        sleep 0.05
        _f=$((_f+1))
    done

    sleep 0.3
}

# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
# PHASE 9 — OUTRO
# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
outro() {
    # Draw below the rainbow box
    _base=$(( ROWS/2 + 4 ))

    goto "$_base" 4; printf "${BOLD_BLUE}"
    _di=0; while [ "$_di" -lt 56 ]; do printf "─"; sleep 0.005; _di=$((_di+1)); done
    printf "${R}"

    goto $((_base + 2)) 4; printf "${BOLD_WHITE}Get started:${R}"
    sleep 0.12
    goto $((_base + 4)) 6
    printf "${BOLD_CYAN}1.${R} ${BOLD_WHITE}addness login${R}           ${DIM}# Login via browser${R}"
    sleep 0.12
    goto $((_base + 5)) 6
    printf "${BOLD_CYAN}2.${R} ${BOLD_WHITE}addness goals list${R}      ${DIM}# View your goals${R}"
    sleep 0.12
    goto $((_base + 6)) 6
    printf "${BOLD_CYAN}3.${R} ${BOLD_WHITE}addness goals context${R}   ${DIM}# Explore goal hierarchy${R}"

    goto $((_base + 8)) 4; printf "${BOLD_BLUE}"
    _di=0; while [ "$_di" -lt 56 ]; do printf "─"; sleep 0.005; _di=$((_di+1)); done
    printf "${R}"

    goto $((_base + 9)) 4;  printf "${DIM}Docs: ${R}${BOLD_BLUE}https://docs.addness.app${R}"
    goto $((_base + 10)) 4; printf "${DIM}Repo: ${R}${BOLD_BLUE}https://github.com/AddnessTech/Addness-cli${R}"

    goto $((ROWS - 1)) 1
    show_cursor
}

# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
# MAIN
# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
main() {
    boot_sequence          # Green terminal boot-up
    glitch_transition      # Matrix-style glitch flash
    blue_wipe              # Blue wave from center outward
    logo_reveal            # Scan beam + sparkle + pulse ×3
    show_banner            # Dissolve + color wave sweep
    fake_install           # Spinner + gradient progress bar
    fireworks_show         # 6 firework bursts
    confetti_burst         # Scattered sparkle particles
    rainbow_finale         # Rainbow wave "Let's Addness it!" + orbiting sparkles
    outro                  # Get started guide
}

main
