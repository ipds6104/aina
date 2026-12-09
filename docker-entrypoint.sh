#!/usr/bin/env bash
set -e

# Setup Antigravity config directory
mkdir -p /root/.gemini/antigravity-cli /root/.gemini/config

# Ensure persistent brain storage across Coolify redeployments
mkdir -p /app/data/brain
if [ -d "/root/.gemini/antigravity-cli/brain" ] && [ ! -L "/root/.gemini/antigravity-cli/brain" ]; then
    cp -rn /root/.gemini/antigravity-cli/brain/* /app/data/brain/ 2>/dev/null || true
    rm -rf /root/.gemini/antigravity-cli/brain
fi
ln -sfn /app/data/brain /root/.gemini/antigravity-cli/brain

# If OAuth token is provided via environment variable (e.g. from Coolify secrets), write it directly
if [ -n "$AINA_OAUTH_TOKEN" ]; then
    echo "Found AINA_OAUTH_TOKEN in environment, writing to credentials store..."
    echo -n "$AINA_OAUTH_TOKEN" > /root/.gemini/antigravity-cli/antigravity-oauth-token
    chmod 600 /root/.gemini/antigravity-cli/antigravity-oauth-token
elif [ -n "$ANTIGRAVITY_OAUTH_TOKEN" ]; then
    echo "Found ANTIGRAVITY_OAUTH_TOKEN in environment, writing to credentials store..."
    echo -n "$ANTIGRAVITY_OAUTH_TOKEN" > /root/.gemini/antigravity-cli/antigravity-oauth-token
    chmod 600 /root/.gemini/antigravity-cli/antigravity-oauth-token
elif [ -n "$AINA_OAUTH_TOKENS" ]; then
    echo "Found AINA_OAUTH_TOKENS in environment, extracting first token to credentials store..."
    FIRST_TOKEN=$(echo "$AINA_OAUTH_TOKENS" | grep -o '{"[^}]*}' | head -n 1)
    if [ -z "$FIRST_TOKEN" ]; then
        FIRST_TOKEN=$(echo "$AINA_OAUTH_TOKENS" | grep -o '"[^"]*"' | head -n 1 | tr -d '"')
    fi
    if [ -z "$FIRST_TOKEN" ]; then
        FIRST_TOKEN=$(echo "$AINA_OAUTH_TOKENS" | cut -d',' -f1 | tr -d ' \n\r')
    fi
    if [ -n "$FIRST_TOKEN" ]; then
        echo -n "$FIRST_TOKEN" > /root/.gemini/antigravity-cli/antigravity-oauth-token
        chmod 600 /root/.gemini/antigravity-cli/antigravity-oauth-token
    fi
elif [ -n "$AINA_OAUTH_TOKEN_1" ]; then
    echo "Found AINA_OAUTH_TOKEN_1 in environment, writing to credentials store..."
    echo -n "$AINA_OAUTH_TOKEN_1" > /root/.gemini/antigravity-cli/antigravity-oauth-token
    chmod 600 /root/.gemini/antigravity-cli/antigravity-oauth-token
fi

# Ensure workspace, data directories, custom skills, and Antigravity config exist
mkdir -p "${AGENT_WORKSPACE:-/app/workspaces/default}/.agents/skills"
mkdir -p "${AGENT_WORKSPACE:-/app/workspaces/default}/knowledge"
mkdir -p "${AGENT_WORKSPACE:-/app/workspaces/default}/scripts"
mkdir -p "$(dirname "${DATABASE_PATH:-/app/data/aina.db}")"
mkdir -p /app/data/assets /app/assets /app/data/custom-skills /app/data/activities
mkdir -p /root/.gemini/config/skills

# Ensure persistent shared_data directory across Coolify redeployments
mkdir -p /app/data/shared_data
ln -sfn /app/data/shared_data /app/shared_data
ln -sfn /app/data/shared_data "${AGENT_WORKSPACE:-/app/workspaces/default}/shared_data"

# Ensure persistent config directory (persona, character, activities, organization) across Coolify redeployments
mkdir -p /app/data/config /app/data/config/history
mkdir -p "${AGENT_WORKSPACE:-/app/workspaces/default}/data"
ln -sfn /app/data/custom-skills "${AGENT_WORKSPACE:-/app/workspaces/default}/data/custom-skills" 2>/dev/null || true
ln -sfn /app/data/activities "${AGENT_WORKSPACE:-/app/workspaces/default}/data/activities" 2>/dev/null || true

for cfg in persona.md character.md activities.md organization.md activities.default.json; do
    # 1. Always keep pristine default template from image available for factory reset
    if [[ "$cfg" == *.md ]]; then
        stem="${cfg%.md}"
        if [ -f "/app/config/${stem}.default.md" ]; then
            cp "/app/config/${stem}.default.md" "/app/data/config/${stem}.default.md" 2>/dev/null || true
        elif [ -f "/app/config/${cfg}" ] && [ ! -f "/app/data/config/${stem}.default.md" ]; then
            cp "/app/config/${cfg}" "/app/data/config/${stem}.default.md" 2>/dev/null || true
        fi
    fi

    # 2. Initialize active config in persistent volume on first deployment if not yet present
    if [ ! -f "/app/data/config/${cfg}" ] && [ -f "/app/config/${cfg}" ]; then
        cp "/app/config/${cfg}" "/app/data/config/${cfg}" 2>/dev/null || true
    fi

    # 3. Symlink /app/config file to persistent storage in /app/data/config
    if [ -f "/app/data/config/${cfg}" ]; then
        ln -sfn "/app/data/config/${cfg}" "/app/config/${cfg}" 2>/dev/null || true
    fi
done

# Ensure persistent Python environment, Patchright/Playwright browsers, and uv cache across Coolify redeployments
export PYTHONUSERBASE="/app/data/python-packages"
mkdir -p "$PYTHONUSERBASE/bin" "$PYTHONUSERBASE/lib/python3.11/site-packages"
export PATH="/app/data/bin:$PYTHONUSERBASE/bin:$PATH"
export PIP_BREAK_SYSTEM_PACKAGES="1"
mkdir -p /etc/pip && printf "[global]\nbreak-system-packages = true\nuser = true\n" > /etc/pip.conf

mkdir -p /app/data/ms-playwright /app/data/cache/uv /root/.cache
if [ -d "/root/.cache/ms-playwright" ] && [ ! -L "/root/.cache/ms-playwright" ]; then
    cp -rn /root/.cache/ms-playwright/* /app/data/ms-playwright/ 2>/dev/null || true
    rm -rf /root/.cache/ms-playwright
fi
ln -sfn /app/data/ms-playwright /root/.cache/ms-playwright
export PLAYWRIGHT_BROWSERS_PATH="/app/data/ms-playwright"
export UV_CACHE_DIR="/app/data/cache/uv"

# Setup default Git author identity and authentication if GH_TOKEN is present
git config --global user.name "${GIT_AUTHOR_NAME:-Aina}" 2>/dev/null || true
git config --global user.email "${GIT_AUTHOR_EMAIL:-aina@localhost}" 2>/dev/null || true

# If GH_TOKEN is not in environment, optionally retrieve from Infisical vault when explicitly configured
if [ -z "$GH_TOKEN" ] && [ -n "$INFISICAL_PROJECT_ID" ] && [ -x "/usr/local/bin/infisical" ]; then
    GH_TOKEN=$(/usr/local/bin/infisical secrets get GH_TOKEN --projectId "$INFISICAL_PROJECT_ID" --env "${INFISICAL_ENV:-dev}" --plain 2>/dev/null || true)
fi

if [ -n "$GH_TOKEN" ]; then
    export GITHUB_TOKEN="$GH_TOKEN"
    git config --global url."https://${GH_TOKEN}@github.com/".insteadOf "https://github.com/" 2>/dev/null || true
fi
gh auth setup-git 2>/dev/null || true


# Sync user custom skills from dedicated Git repository if configured
if [ -n "$USER_SKILLS_REPO" ]; then
    echo "Syncing user custom skills from $USER_SKILLS_REPO..."
    if [ ! -d "/app/data/custom-skills/.git" ]; then
        git clone "$USER_SKILLS_REPO" /app/data/custom-skills 2>/dev/null || true
    else
        (cd /app/data/custom-skills && git pull --rebase) 2>/dev/null || true
    fi
fi

# Resolve optional Pluggable Knowledge Base Repository (AINA_KB_REPO / KNOWLEDGE_BASE_REPO / AINA_KB_DIR / kb_mount.json)
WS_PATH="${AGENT_WORKSPACE:-/app/workspaces/default}"
RESOLVED_KB_REPO="${KNOWLEDGE_BASE_REPO:-$AINA_KB_REPO}"
RESOLVED_KB_DIR="${AINA_KB_DIR:-${KNOWLEDGE_BASE_DIR:-$AGENT_KB_DIR}}"

if [ -n "$RESOLVED_KB_REPO" ]; then
    TARGET_KB_DIR="${RESOLVED_KB_DIR:-/app/data/knowledge-base}"
    echo "Syncing plugged Knowledge Base repository to $TARGET_KB_DIR..."
    if [ ! -d "$TARGET_KB_DIR/.git" ]; then
        mkdir -p "$(dirname "$TARGET_KB_DIR")"
        git clone "$RESOLVED_KB_REPO" "$TARGET_KB_DIR" 2>/dev/null || true
    else
        (cd "$TARGET_KB_DIR" && git pull --rebase --autostash) 2>/dev/null || true
    fi
    RESOLVED_KB_DIR="$TARGET_KB_DIR"
fi

if [ -z "$RESOLVED_KB_DIR" ]; then
    for mount_file in "$WS_PATH/.agents/kb_mount.json" "/app/data/kb_mount.json"; do
        if [ -f "$mount_file" ]; then
            CAND_KB=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1])).get("kb_dir",""))' "$mount_file" 2>/dev/null || true)
            if [ -n "$CAND_KB" ] && [ -d "$CAND_KB" ]; then
                RESOLVED_KB_DIR="$CAND_KB"
                break
            fi
        fi
    done
fi

if [ -z "$RESOLVED_KB_DIR" ] && { [ -d "/app/data/knowledge-base/.git" ] || [ -d "/app/data/knowledge-base/knowledge" ]; }; then
    RESOLVED_KB_DIR="/app/data/knowledge-base"
fi

# Multi-entry skills.json discovery bridge for Antigravity CLI (agy >= 1.5.27 enforces strict workspace containment):
# 1) Workspace `.agents/skills.json` holds ONLY paths whose realpath stays strictly inside `$WS_PATH`.
# 2) Global `~/.gemini/config/skills.json` declares external absolute skill roots (core, persistent custom skills, plugged KB).
python3 - "$WS_PATH" "$RESOLVED_KB_DIR" "${HOME:-/root}/.gemini/config" << 'PYEOF' 2>/dev/null || true
import json, os, sys

ws = sys.argv[1]
kb = sys.argv[2] if len(sys.argv) > 2 else ""
global_cfg = sys.argv[3] if len(sys.argv) > 3 else "/root/.gemini/config"
ws_real = os.path.realpath(ws)

def is_within_workspace(rel_or_abs):
    cand = rel_or_abs if os.path.isabs(rel_or_abs) else os.path.join(ws, rel_or_abs)
    real = os.path.realpath(cand)
    return real == ws_real or real.startswith(ws_real + os.sep)

ws_entries = []
if is_within_workspace("skills"):
    ws_entries.append({"path": "skills"})

global_entries = []
for ext in ("/app/skills", "/app/data/custom-skills"):
    if os.path.isdir(ext):
        global_entries.append({"path": ext})

if kb and os.path.isdir(kb):
    for sub in (".agents/skills", "skills"):
        p = os.path.join(kb, sub)
        if os.path.isdir(p):
            if is_within_workspace(p):
                rel = os.path.relpath(os.path.realpath(p), ws_real)
                if not any(e["path"] == rel for e in ws_entries):
                    ws_entries.append({"path": rel})
            elif not any(e["path"] == p for e in global_entries):
                global_entries.append({"path": p})

os.makedirs(os.path.join(ws, ".agents"), exist_ok=True)
with open(os.path.join(ws, ".agents", "skills.json"), "w") as f:
    json.dump({"entries": ws_entries}, f, indent=2)
    f.write("\n")

os.makedirs(global_cfg, exist_ok=True)
with open(os.path.join(global_cfg, "skills.json"), "w") as f:
    json.dump({"entries": global_entries}, f, indent=2)
    f.write("\n")
PYEOF

# Mount/Sync built-in skills from image to global config and workspace
if [ -d "/app/skills" ]; then
    cp -r /app/skills/* /root/.gemini/config/skills/ 2>/dev/null || true
    cp -r /app/skills/* "${AGENT_WORKSPACE:-/app/workspaces/default}/.agents/skills/" 2>/dev/null || true
    mkdir -p "${AGENT_WORKSPACE:-/app/workspaces/default}/skills"
    cp -r /app/skills/* "${AGENT_WORKSPACE:-/app/workspaces/default}/skills/" 2>/dev/null || true
    chmod -R +x /root/.gemini/config/skills/*/scripts 2>/dev/null || true
    chmod -R +x "${AGENT_WORKSPACE:-/app/workspaces/default}/.agents/skills"/*/scripts 2>/dev/null || true
    chmod -R +x "${AGENT_WORKSPACE:-/app/workspaces/default}/skills"/*/scripts 2>/dev/null || true
    ln -sf /app/skills/whatsmeow/scripts/wa_tool.py /usr/local/bin/wa_tool 2>/dev/null || true
    ln -sf /app/skills/gdrive/scripts/gdrive_tool.py /usr/local/bin/gdrive_tool 2>/dev/null || true
    ln -sf /app/skills/vision-document-extractor/scripts/doc_extract.py /usr/local/bin/agy-doc-extract 2>/dev/null || true
    ln -sf /app/skills/vision-document-extractor/scripts/doc_extract.py /usr/local/bin/doc_extract 2>/dev/null || true
    ln -sf /app/skills/infisical/scripts/secret_tool.py /usr/local/bin/secret_tool 2>/dev/null || true
    ln -sf /app/skills/infisical/scripts/secret_tool.py /usr/local/bin/secret-broker 2>/dev/null || true
    ln -sf /app/skills/infisical/scripts/secret_tool.py /usr/local/bin/secret_broker 2>/dev/null || true
    ln -sf /app/skills/event-triage/scripts/event_triage_tool.py /usr/local/bin/event_triage_tool 2>/dev/null || true
    ln -sf /app/skills/skill-builder/scripts/skill_scaffolder.py /usr/local/bin/skill_scaffolder 2>/dev/null || true
    ln -sf /app/skills/skill-builder/scripts/skill_scaffolder.py /usr/local/bin/skill-scaffolder 2>/dev/null || true
    ln -sf /app/skills/skill-builder/scripts/skill_scaffolder.py /usr/local/bin/custom-skill 2>/dev/null || true
fi

# Link user custom skills into workspace discovery directory (atomic symlink avoids recursive cp -r nesting and split-brain)
if [ -d "/app/data/custom-skills" ]; then
    WS_SKILLS_DIR="${AGENT_WORKSPACE:-/app/workspaces/default}/.agents/skills"
    mkdir -p "$WS_SKILLS_DIR"
    for skill_dir in /app/data/custom-skills/*; do
        if [ -d "$skill_dir" ] && [ -f "$skill_dir/SKILL.md" ]; then
            skill_name=$(basename "$skill_dir")
            target_link="$WS_SKILLS_DIR/$skill_name"
            if [ -L "$target_link" ] || [ -e "$target_link" ]; then
                rm -rf "$target_link"
            fi
            ln -sfn "$skill_dir" "$target_link"
            chmod -R +x "$skill_dir/scripts" 2>/dev/null || true
        fi
    done
fi

# Link skills from plugged external Knowledge Base repository safely without clobbering core skills
if [ -n "$RESOLVED_KB_DIR" ] && [ -d "$RESOLVED_KB_DIR" ]; then
    WS_SKILLS_DIR="$WS_PATH/.agents/skills"
    mkdir -p "$WS_SKILLS_DIR"
    for kb_skill_root in "$RESOLVED_KB_DIR/.agents/skills" "$RESOLVED_KB_DIR/skills"; do
        if [ -d "$kb_skill_root" ]; then
            for skill_dir in "$kb_skill_root"/*; do
                if [ -d "$skill_dir" ] && [ -f "$skill_dir/SKILL.md" ]; then
                    skill_name=$(basename "$skill_dir")
                    target_link="$WS_SKILLS_DIR/$skill_name"
                    if [ -d "$target_link" ] && [ ! -L "$target_link" ]; then
                        continue
                    fi
                    ln -sfn "$skill_dir" "$target_link"
                    chmod -R +x "$skill_dir/scripts" 2>/dev/null || true
                fi
            done
        fi
    done
    # Only bridge `<workspace>/knowledge` -> `<kb>/knowledge` when workspace has no existing real knowledge folder
    if [ -d "$RESOLVED_KB_DIR/knowledge" ] && { [ ! -e "$WS_PATH/knowledge" ] || [ -L "$WS_PATH/knowledge" ]; }; then
        ln -sfn "$RESOLVED_KB_DIR/knowledge" "$WS_PATH/knowledge" 2>/dev/null || true
    fi
fi

# Optional Infisical machine identity auto-authentication (only when explicitly configured by operator)
if [ -n "$INFISICAL_DOMAIN" ] && [ -n "$INFISICAL_PROJECT_ID" ] && [ -n "$INFISICAL_CLIENT_ID" ] && [ -n "$INFISICAL_CLIENT_SECRET" ] && [ -x "/usr/local/bin/infisical" ]; then
    echo "Authenticating Infisical CLI with machine identity..."
    mkdir -p /root/.infisical
    /usr/local/bin/infisical login --domain "$INFISICAL_DOMAIN" \
        --method=universal-auth \
        --client-id="$INFISICAL_CLIENT_ID" \
        --client-secret="$INFISICAL_CLIENT_SECRET" \
        --plain > /root/.infisical/cached_token 2>/dev/null || true
    chmod 600 /root/.infisical/cached_token 2>/dev/null || true

    # Auto-retrieve OIDC secrets from Infisical vault if configured
    if [ -f "/root/.infisical/cached_token" ]; then
        [ -z "$OIDC_ENABLED" ] && export OIDC_ENABLED=$(/usr/local/bin/infisical secrets get AINA_OIDC_ENABLED --projectId "$INFISICAL_PROJECT_ID" --env "${INFISICAL_ENV:-dev}" --plain 2>/dev/null || true)
        [ -z "$OIDC_ISSUER_URL" ] && export OIDC_ISSUER_URL=$(/usr/local/bin/infisical secrets get AINA_OIDC_ISSUER_URL --projectId "$INFISICAL_PROJECT_ID" --env "${INFISICAL_ENV:-dev}" --plain 2>/dev/null || true)
        [ -z "$OIDC_CLIENT_ID" ] && export OIDC_CLIENT_ID=$(/usr/local/bin/infisical secrets get AINA_OIDC_CLIENT_ID --projectId "$INFISICAL_PROJECT_ID" --env "${INFISICAL_ENV:-dev}" --plain 2>/dev/null || true)
        [ -z "$OIDC_CLIENT_SECRET" ] && export OIDC_CLIENT_SECRET=$(/usr/local/bin/infisical secrets get AINA_OIDC_CLIENT_SECRET --projectId "$INFISICAL_PROJECT_ID" --env "${INFISICAL_ENV:-dev}" --plain 2>/dev/null || true)
        [ -z "$OIDC_REDIRECT_URI" ] && export OIDC_REDIRECT_URI=$(/usr/local/bin/infisical secrets get AINA_OIDC_REDIRECT_URI --projectId "$INFISICAL_PROJECT_ID" --env "${INFISICAL_ENV:-dev}" --plain 2>/dev/null || true)
        [ -z "$OIDC_PROVIDER_NAME" ] && export OIDC_PROVIDER_NAME=$(/usr/local/bin/infisical secrets get AINA_OIDC_PROVIDER_NAME --projectId "$INFISICAL_PROJECT_ID" --env "${INFISICAL_ENV:-dev}" --plain 2>/dev/null || true)
        [ -z "$OIDC_ADMIN_USERS" ] && export OIDC_ADMIN_USERS=$(/usr/local/bin/infisical secrets get AINA_OIDC_ADMIN_USERS --projectId "$INFISICAL_PROJECT_ID" --env "${INFISICAL_ENV:-dev}" --plain 2>/dev/null || true)
    fi
fi



# Optional Google OAuth client secrets or token from environment variable
if [ -n "$GOOGLE_CLIENT_SECRETS_JSON" ] && [ ! -f /app/config/client_secrets.json ]; then
    echo "Found GOOGLE_CLIENT_SECRETS_JSON in environment, writing to /app/config/client_secrets.json..."
    echo -n "$GOOGLE_CLIENT_SECRETS_JSON" > /app/config/client_secrets.json
    chmod 600 /app/config/client_secrets.json
fi
if [ -n "$GOOGLE_TOKEN_JSON" ] && [ ! -f /app/data/google_token.json ]; then
    echo "Found GOOGLE_TOKEN_JSON in environment, writing to /app/data/google_token.json..."
    echo -n "$GOOGLE_TOKEN_JSON" > /app/data/google_token.json
    chmod 600 /app/data/google_token.json
fi

# Sync runtime sandbox GEMINI.md rules into workspace if provided
if [ -f "/app/config/sandbox.GEMINI.md" ]; then
    cp /app/config/sandbox.GEMINI.md "${AGENT_WORKSPACE:-/app/workspaces/default}/GEMINI.md" 2>/dev/null || true
fi

# Ensure google-chrome alias is available for agy headless browser
if [ ! -x "/usr/bin/google-chrome" ] && [ -x "/usr/bin/chromium" ]; then
    ln -s /usr/bin/chromium /usr/bin/google-chrome 2>/dev/null || true
fi

# Persistent Anti-Downgrade Antigravity CLI (`agy`) Bridge (Phase 21)
# Keeps canary-upgraded `agy` in persistent `/app/data/bin/agy` across Coolify redeployments,
# promotes image binary only if strictly newer semver, and unifies symlinks (0 split-brain).
mkdir -p /app/data/bin /root/.local/bin
IMAGE_AGY_BIN="/root/.local/bin/agy"
PERSIST_AGY_BIN="/app/data/bin/agy"
if [ -f "$IMAGE_AGY_BIN" ] && [ ! -L "$IMAGE_AGY_BIN" ]; then
    if [ ! -x "$PERSIST_AGY_BIN" ]; then
        echo "Seeding persistent agy binary into $PERSIST_AGY_BIN..."
        cp "$IMAGE_AGY_BIN" "${PERSIST_AGY_BIN}.tmp" && chmod +x "${PERSIST_AGY_BIN}.tmp" && mv -f "${PERSIST_AGY_BIN}.tmp" "$PERSIST_AGY_BIN"
    else
        IMG_VER=$(AGY_CLI_DISABLE_AUTO_UPDATE=1 "$IMAGE_AGY_BIN" --version 2>/dev/null | head -n 1 | tr -d '[:space:]' || true)
        PER_VER=$(AGY_CLI_DISABLE_AUTO_UPDATE=1 "$PERSIST_AGY_BIN" --version 2>/dev/null | head -n 1 | tr -d '[:space:]' || true)
        if [ -n "$IMG_VER" ] && [ -n "$PER_VER" ] && [ "$IMG_VER" != "$PER_VER" ]; then
            NEWER=$(printf '%s\n%s\n' "$IMG_VER" "$PER_VER" | sort -V | tail -n 1)
            if [ "$NEWER" = "$IMG_VER" ]; then
                echo "Promoting newer image agy binary ($PER_VER -> $IMG_VER) into $PERSIST_AGY_BIN..."
                cp "$PERSIST_AGY_BIN" "${PERSIST_AGY_BIN}.prev" 2>/dev/null || true
                cp "$IMAGE_AGY_BIN" "${PERSIST_AGY_BIN}.tmp" && chmod +x "${PERSIST_AGY_BIN}.tmp" && mv -f "${PERSIST_AGY_BIN}.tmp" "$PERSIST_AGY_BIN"
            else
                echo "Preserving newer persistent agy binary ($PER_VER over image $IMG_VER; anti-downgrade active)."
            fi
        fi
    fi
    ln -sfn "$PERSIST_AGY_BIN" /root/.local/bin/agy
    ln -sfn "$PERSIST_AGY_BIN" /usr/local/bin/agy
elif [ -x "$PERSIST_AGY_BIN" ]; then
    ln -sfn "$PERSIST_AGY_BIN" /root/.local/bin/agy
    ln -sfn "$PERSIST_AGY_BIN" /usr/local/bin/agy
fi

# Prevent silent mid-turn self-update mutations in production unless operator explicitly opts in
case "${AINA_AGY_ALLOW_AUTO_UPDATE:-false}" in
    true|1|yes|TRUE|YES) ;;
    *) export AGY_CLI_DISABLE_AUTO_UPDATE=1 ;;
esac

# Make sure agy is in PATH
export PATH="/app/data/bin:/root/.local/bin:/usr/local/bin:$PATH"

exec "$@"
