#!/bin/sh
# Addness CLI installer
# Usage: curl -fsSL https://cli.addness.app/install.sh | sh
set -e

# --- Colors (only when outputting to terminal) ---
if [ -t 1 ]; then
    RESET='\033[0m'
    BOLD='\033[1m'
    DIM='\033[2m'
    ITALIC='\033[3m'
    RED='\033[0;31m'
    GREEN='\033[0;32m'
    YELLOW='\033[0;33m'
    BLUE='\033[0;34m'
    MAGENTA='\033[0;35m'
    CYAN='\033[0;36m'
    WHITE='\033[0;37m'
    BOLD_RED='\033[1;31m'
    BOLD_GREEN='\033[1;32m'
    BOLD_YELLOW='\033[1;33m'
    BOLD_BLUE='\033[1;34m'
    BOLD_CYAN='\033[1;36m'
    BOLD_MAGENTA='\033[1;35m'
    BOLD_WHITE='\033[1;37m'
    BG_BLUE='\033[44m'
    BG_BLACK='\033[40m'
else
    RESET=''
    BOLD=''
    DIM=''
    ITALIC=''
    RED=''
    GREEN=''
    YELLOW=''
    BLUE=''
    MAGENTA=''
    CYAN=''
    WHITE=''
    BOLD_RED=''
    BOLD_GREEN=''
    BOLD_YELLOW=''
    BOLD_BLUE=''
    BOLD_CYAN=''
    BOLD_MAGENTA=''
    BOLD_WHITE=''
    BG_BLUE=''
    BG_BLACK=''
fi

GITHUB_REPO="AddnessTech/Addness-cli"
INSTALL_DIR="/usr/local/bin"
BINARY_NAME="addness"

# --- Output helpers ---
info() {
    printf "  ${DIM}%s${RESET}\n" "$1"
}

step() {
    printf "  ${BOLD_CYAN}>>>${RESET} %s\n" "$1"
}

success() {
    printf "  ${BOLD_GREEN} OK${RESET} %s\n" "$1"
}

warn() {
    printf "  ${YELLOW}WARN${RESET} %s\n" "$1"
}

error() {
    printf "  ${RED}ERROR${RESET} %s\n" "$1" >&2
    exit 1
}

# --- Utilities ---
typewrite() {
    text="$1"
    delay="${2:-0.03}"
    i=0
    while [ "$i" -lt "${#text}" ]; do
        char=$(printf '%s' "$text" | cut -c$((i + 1)))
        printf '%s' "$char"
        sleep "$delay"
        i=$((i + 1))
    done
}

sleep_ms() {
    # Accepts milliseconds, converts to seconds for sleep
    ms="$1"
    sleep "$(printf '0.%03d' "$ms")"
}

clear_line() {
    printf '\033[2K\r'
}

move_up() {
    lines="${1:-1}"
    printf '\033[%dA' "$lines"
}

hide_cursor() {
    printf '\033[?25l'
}

show_cursor() {
    printf '\033[?25h'
}

# --- Animated spinner ---
spinner() {
    pid="$1"
    msg="$2"
    frames='⠋ ⠙ ⠹ ⠸ ⠼ ⠴ ⠦ ⠧ ⠇ ⠏'
    i=0
    while kill -0 "$pid" 2>/dev/null; do
        frame=$(echo "$frames" | cut -d' ' -f$((i % 10 + 1)))
        printf '\r  %b%s%b %s' "$BOLD_CYAN" "$frame" "$RESET" "$msg"
        sleep 0.08
        i=$((i + 1))
    done
    printf '\r'
    clear_line
}

# --- Progress bar ---
progress_bar() {
    label="$1"
    duration="$2"
    width=30
    steps=20
    i=0
    while [ "$i" -le "$steps" ]; do
        filled=$((i * width / steps))
        empty=$((width - filled))
        pct=$((i * 100 / steps))
        bar=""
        j=0
        while [ "$j" -lt "$filled" ]; do
            bar="${bar}█"
            j=$((j + 1))
        done
        j=0
        while [ "$j" -lt "$empty" ]; do
            bar="${bar}░"
            j=$((j + 1))
        done
        printf '\r  %b%s%b [%b%s%b] %3d%%' \
            "$BOLD_WHITE" "$label" "$RESET" \
            "$BOLD_BLUE" "$bar" "$RESET" \
            "$pct"
        sleep "$(printf '%s' "$duration / $steps" | bc -l 2>/dev/null || echo 0.03)"
        i=$((i + 1))
    done
    printf '\r'
    clear_line
}

# --- Particle burst effect ---
particle_burst() {
    hide_cursor
    frames_data="
    .  *  .     .  *  .
 *    . * .  *    .  *
   .  *  . *  .  *  .
 .  *  .  .  .  *  .  .
    *  . *  *  . *  .
"
    printf "%b" "$BOLD_CYAN"
    echo "$frames_data" | while IFS= read -r line; do
        [ -z "$line" ] && continue
        printf "                %s\n" "$line"
        sleep 0.06
    done
    printf "%b" "$RESET"
    sleep 0.15
    # Clean up the particles
    lines=$(echo "$frames_data" | grep -c '.' || true)
    i=0
    while [ "$i" -lt "$lines" ]; do
        move_up 1
        clear_line
        i=$((i + 1))
    done
}

# --- The Addness logo in ASCII art ---
# Thick swoosh leaf with eye opening + thin diagonal crossing upper-right
# Faithful to the actual logo shape (123.png)
draw_logo() {
    hide_cursor
    printf "\n"

    S="\033[48;5;27m\033[1;37m"  # Bold white on brand-blue
    R="${RESET}"
    BE=72  # Right edge column for uniform box width

    logo_line() { printf "        ${S} %s\033[${BE}G ${R}\n" "$1"; sleep 0.04; }

    logo_line ""
    logo_line "                                                      █"
    logo_line "                                                    ██"
    logo_line "                                                  ██"
    logo_line "                       ▄▄████████████▄       ▄▄██"
    logo_line "                  ▄████▀▀         ▀▀████████▀▀"
    logo_line "             ▄████▀▀           ▄▄██████▀▀"
    logo_line "         ▄█████▀            ▄▄██████▀▀"
    logo_line "       ███████▀          ▄██████▀▀"
    logo_line "     ████████▀        ▄█████▀▀"
    logo_line "     █████████▄    ▄████▀▀"
    logo_line "      ▀██████████████▀"
    logo_line "        ▀▀▀█████▀▀"
    logo_line ""

    printf "\n"
    show_cursor
}

# --- Giant "Let's Addness it!" banner ---
big_banner() {
    hide_cursor
    printf "\n"

    # Gradient colors for the banner
    C1='\033[38;5;27m'   # Deep blue
    C2='\033[38;5;33m'   # Blue
    C3='\033[38;5;39m'   # Light blue
    C4='\033[38;5;45m'   # Cyan
    C5='\033[38;5;51m'   # Bright cyan
    C6='\033[38;5;87m'   # Light cyan
    R="${RESET}"
    B="${BOLD}"

    # "LET'S" in block letters
    line1="${B}${C1}    ██╗     ███████╗████████╗ ██╗ ███████╗${R}"
    line2="${B}${C1}    ██║     ██╔════╝╚══██╔══╝ ██║ ██╔════╝${R}"
    line3="${B}${C2}    ██║     █████╗     ██║    ████╗███████╗${R}"
    line4="${B}${C2}    ██║     ██╔══╝     ██║    ╚██╔╝╚════██║${R}"
    line5="${B}${C3}    ███████╗███████╗   ██║     ██║ ███████║${R}"
    line6="${B}${C3}    ╚══════╝╚══════╝   ╚═╝     ╚═╝ ╚══════╝${R}"

    for line in "$line1" "$line2" "$line3" "$line4" "$line5" "$line6"; do
        printf "%b\n" "$line"
        sleep 0.03
    done
    printf "\n"

    # "ADDNESS" in block letters
    line1="${B}${C3}     █████╗ ██████╗ ██████╗ ███╗   ██╗███████╗███████╗███████╗${R}"
    line2="${B}${C4}    ██╔══██╗██╔══██╗██╔══██╗████╗  ██║██╔════╝██╔════╝██╔════╝${R}"
    line3="${B}${C4}    ███████║██║  ██║██║  ██║██╔██╗ ██║█████╗  ███████╗███████╗${R}"
    line4="${B}${C5}    ██╔══██║██║  ██║██║  ██║██║╚██╗██║██╔══╝  ╚════██║╚════██║${R}"
    line5="${B}${C5}    ██║  ██║██████╔╝██████╔╝██║ ╚████║███████╗███████║███████║${R}"
    line6="${B}${C6}    ╚═╝  ╚═╝╚═════╝ ╚═════╝ ╚═╝  ╚═══╝╚══════╝╚══════╝╚══════╝${R}"

    for line in "$line1" "$line2" "$line3" "$line4" "$line5" "$line6"; do
        printf "%b\n" "$line"
        sleep 0.03
    done
    printf "\n"

    # "IT!" in block letters
    line1="${B}${C5}              ██╗████████╗██╗${R}"
    line2="${B}${C5}              ██║╚══██╔══╝██║${R}"
    line3="${B}${C6}              ██║   ██║   ██║${R}"
    line4="${B}${C6}              ██║   ██║   ╚═╝${R}"
    line5="${B}${C6}              ██║   ██║   ██╗${R}"
    line6="${B}${C6}              ╚═╝   ╚═╝   ╚═╝${R}"

    for line in "$line1" "$line2" "$line3" "$line4" "$line5" "$line6"; do
        printf "%b\n" "$line"
        sleep 0.03
    done

    printf "\n"
    show_cursor
}

# --- Animated tagline ---
animated_tagline() {
    hide_cursor
    printf "    "
    typewrite "The CLI for Addness" 0.04
    printf "${DIM} — manage your goals from the terminal${RESET}"
    printf "\n\n"
    show_cursor
}

# --- Fancy divider ---
divider() {
    hide_cursor
    D="${DIM}"
    C="${BOLD_BLUE}"
    R="${RESET}"
    printf "    ${C}"
    i=0
    while [ "$i" -lt 56 ]; do
        printf "─"
        sleep 0.008
        i=$((i + 1))
    done
    printf "${R}\n\n"
    show_cursor
}

# --- Detect platform ---
detect_platform() {
    os=$(uname -s)
    arch=$(uname -m)

    case "$os" in
        Linux)  os="unknown-linux-gnu" ;;
        Darwin) os="apple-darwin" ;;
        *)      error "Unsupported OS: $os" ;;
    esac

    case "$arch" in
        x86_64)  arch="x86_64" ;;
        aarch64) arch="aarch64" ;;
        arm64)   arch="aarch64" ;;
        *)       error "Unsupported architecture: $arch" ;;
    esac

    PLATFORM="${arch}-${os}"
}

# --- Detect latest version ---
detect_version() {
    step "Checking latest version..."
    VERSION=$(curl -fsSL "https://api.github.com/repos/${GITHUB_REPO}/releases/latest" \
        | grep '"tag_name"' \
        | sed -E 's/.*"tag_name": *"([^"]+)".*/\1/')

    if [ -z "$VERSION" ]; then
        error "Could not detect latest version. Check https://github.com/${GITHUB_REPO}/releases"
    fi

    success "Latest version: ${BOLD_WHITE}${VERSION}${RESET}"
}

# --- Download and install ---
download_and_install() {
    archive_name="${BINARY_NAME}-${VERSION}-${PLATFORM}.tar.gz"
    download_url="https://github.com/${GITHUB_REPO}/releases/download/${VERSION}/${archive_name}"

    tmp_dir=$(mktemp -d)
    trap 'rm -rf "$tmp_dir"; show_cursor' EXIT

    step "Downloading ${BOLD_WHITE}${archive_name}${RESET}..."
    if ! curl --fail --location --progress-bar --output "${tmp_dir}/${archive_name}" "$download_url"; then
        error "Download failed. URL: ${download_url}"
    fi
    success "Downloaded"

    step "Extracting..."
    tar -xzf "${tmp_dir}/${archive_name}" -C "$tmp_dir"
    success "Extracted"

    step "Installing to ${BOLD_WHITE}${INSTALL_DIR}/${BINARY_NAME}${RESET}..."
    if [ -w "$INSTALL_DIR" ]; then
        mv "${tmp_dir}/${BINARY_NAME}" "${INSTALL_DIR}/${BINARY_NAME}"
    else
        info "(requires sudo)"
        sudo mv "${tmp_dir}/${BINARY_NAME}" "${INSTALL_DIR}/${BINARY_NAME}"
    fi
    chmod +x "${INSTALL_DIR}/${BINARY_NAME}"
    success "Installed"
}

# --- Verify installation ---
verify() {
    if command -v "$BINARY_NAME" > /dev/null 2>&1; then
        installed_version=$("$BINARY_NAME" --version 2>/dev/null || echo "unknown")
        printf "\n"
        printf "  ${BOLD_GREEN}✓${RESET} ${BOLD_WHITE}addness${RESET} ${DIM}${installed_version}${RESET}\n"
        printf "  ${DIM}Installed to ${INSTALL_DIR}/${BINARY_NAME}${RESET}\n"
    else
        warn "${BINARY_NAME} was installed but is not in your PATH"
        printf "  ${DIM}Add this to your shell profile:${RESET}\n"
        printf "  ${BOLD_WHITE}export PATH=\"${INSTALL_DIR}:\$PATH\"${RESET}\n"
    fi
}

# --- Celebration ---
celebrate() {
    hide_cursor
    printf "\n"

    C1='\033[38;5;33m'
    C2='\033[38;5;39m'
    C3='\033[38;5;45m'
    C4='\033[38;5;51m'
    R="${RESET}"

    # Firework burst 1
    printf "  ${C1}        .  ${C2}*  ${C3}.      ${C4}*  ${C1}.${R}\n"
    sleep 0.06
    printf "  ${C2}     *    ${C3}·  ${C4}  *  ${C1}·    ${C2}*${R}\n"
    sleep 0.06
    printf "  ${C3}       .  ${C4}✦  ${C1}·  ${C2}*  ${C3}.${R}\n"
    sleep 0.06
    printf "  ${C4}    *  ${C1}.  ${C2}·  ${C3}*  ${C4}.  ${C1}·${R}\n"
    sleep 0.06
    printf "  ${C1}       ${C2}·  ${C3}*  ${C4}.  ${C1}·  ${C2}.${R}\n"
    sleep 0.15

    printf "\n"

    # The one-liner: "Let's Addness it!"
    printf "  ${BOLD}"
    typewrite "  ╔══════════════════════════════════╗" 0.01
    printf "\n"
    printf "  ║  ${R}"
    sleep 0.1

    # Dramatic reveal of the tagline
    C='\033[38;5;39m'
    printf "${BOLD}${C}"
    typewrite "  ✨  Let's Addness it!  ✨" 0.06
    printf "${R}"
    printf "  ${BOLD}║\n"

    printf "  "
    typewrite "  ╚══════════════════════════════════╝" 0.01
    printf "${R}\n"

    printf "\n"
    show_cursor
}

# --- Outro ---
outro() {
    printf "\n"
    divider
    printf "  ${BOLD_WHITE}Get started:${RESET}\n"
    printf "\n"
    printf "    ${BOLD_CYAN}1.${RESET} ${BOLD_WHITE}addness login${RESET}           ${DIM}# Login via browser${RESET}\n"
    printf "    ${BOLD_CYAN}2.${RESET} ${BOLD_WHITE}addness goals list${RESET}      ${DIM}# View your goals${RESET}\n"
    printf "    ${BOLD_CYAN}3.${RESET} ${BOLD_WHITE}addness goals context${RESET}   ${DIM}# Explore goal hierarchy${RESET}\n"
    printf "\n"
    divider
    printf "  ${DIM}Docs: ${RESET}${BOLD_BLUE}https://docs.addness.app${RESET}\n"
    printf "  ${DIM}Repo: ${RESET}${BOLD_BLUE}https://github.com/${GITHUB_REPO}${RESET}\n"
    printf "\n"
}

# --- Main ---
main() {
    printf '\033[2J\033[H'  # Clear screen

    draw_logo
    big_banner
    animated_tagline
    divider

    detect_platform
    detect_version
    download_and_install
    verify

    celebrate
    outro
}

main
