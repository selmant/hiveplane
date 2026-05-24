import type { Dispatch, SetStateAction } from "react";
import { Link } from "wouter";
import { workspaceRoutes } from "../../../lib/routes";

import { splitLineList } from "../../../lib/parse";
import { useLlmSecretRefs, useModelProfiles } from "../../llm/llmQueries";
import {
  ErrorList,
  SelectField,
  SectionNote,
  TextField,
  TextareaField,
  sectionErrors,
  type AgentDraft,
  type AgentRuntimeValue,
  type ResourceDraftState,
  type SandboxLevelValue,
  type ValidationDetail,
} from "./shared";
import styles from "./AgentEditor.module.css";
import formStyles from "../ResourceEditorForm.module.css";
import { IconAnthropic, IconGoogle, IconOllama, IconOpenAI } from "../icons";

const agentImageOptions = [
  "ghcr.io/hiveplane/echo-agent:latest",
  "ghcr.io/hiveplane/research-agent:1.0.0",
  "ghcr.io/hiveplane/codex-agent:latest",
];

const resourceProfiles = {
  tiny: {
    limits: { cpu: "500m", memory: "256Mi" },
    requests: { cpu: "100m", memory: "128Mi" },
  },
  standard: {
    limits: { cpu: "1", memory: "512Mi" },
    requests: { cpu: "250m", memory: "256Mi" },
  },
  heavy: {
    limits: { cpu: "2", memory: "1Gi" },
    requests: { cpu: "500m", memory: "512Mi" },
  },
} as const;

const providerPathPresets = [
  { label: "OpenAI chat", value: "v1/chat/completions" },
  { label: "OpenAI responses", value: "v1/responses" },
  { label: "Anthropic messages", value: "v1/messages" },
];

function providerIcon(provider: string) {
  switch (provider) {
    case "anthropic":
      return <IconAnthropic />;
    case "google":
      return <IconGoogle />;
    case "ollama":
      return <IconOllama />;
    case "openai":
    default:
      return <IconOpenAI />;
  }
}

function stringifyJson(value: unknown): string {
  return JSON.stringify(value, null, 2);
}

function runtimeIdentityValue(value: string, fallback: string): string {
  const trimmed = value.trim();
  return trimmed.length > 0 ? trimmed : fallback;
}

interface AgentEditorProps {
  companyId: string;
  draft: AgentDraft;
  loading: boolean;
  mode: "create" | "edit";
  validationDetails: ValidationDetail[];
  setDraft: Dispatch<SetStateAction<ResourceDraftState>>;
}

export function AgentEditor({
  companyId,
  draft,
  loading,
  validationDetails,
  setDraft,
}: AgentEditorProps) {
  const secretRefsQuery = useLlmSecretRefs(companyId);
  const modelProfilesQuery = useModelProfiles(companyId);
  const updateDraft = (patch: Partial<AgentDraft>) => {
    setDraft((current) => ({ ...(current as AgentDraft), ...patch }));
  };
  const secretRefs = secretRefsQuery.data ?? [];
  const modelProfiles = modelProfilesQuery.data ?? [];
  const selectedProfile =
    modelProfiles.find((item) => item.name === draft.modelProfileRef) ?? null;
  const runtimeAgentName = runtimeIdentityValue(draft.name, "<agent-name>");
  const runtimeNamespace = runtimeIdentityValue(draft.namespace, "<namespace>");
  const runtimeServiceAccount = `hiveplane-agent-${runtimeAgentName}`;
  const providerOptions = Array.from(
    new Set(
      [
        ...modelProfiles.map((item) => item.provider),
        ...secretRefs.map((item) => item.provider),
        draft.modelProvider,
      ].filter((item) => item.length > 0),
    ),
  );

  function applyProfile(profileName: string) {
    if (profileName.length === 0) {
      updateDraft({ modelProfileRef: "" });
      return;
    }
    const profile = modelProfiles.find((item) => item.name === profileName);
    updateDraft({
      modelProfileRef: profileName,
      modelProvider: profile?.provider ?? draft.modelProvider,
      modelName: profile?.modelName ?? draft.modelName,
      modelSecretRef: profile?.defaultSecretRef ?? draft.modelSecretRef,
    });
  }

  function applyResourceProfile(profile: keyof typeof resourceProfiles) {
    const selected = resourceProfiles[profile];
    updateDraft({
      limitsJson: stringifyJson(selected.limits),
      requestsJson: stringifyJson(selected.requests),
    });
  }

  function appendProviderPath(value: string) {
    const current = splitLineList(draft.allowedEndpoints);
    if (!current.includes(value)) {
      updateDraft({ allowedEndpoints: [...current, value].join("\n") });
    }
  }

  return (
    <>
      {/* Runtime section */}
      <div className={styles.section}>
        <p className={`state-eyebrow ${styles["section-legend"]}`}>Runtime</p>
        <div className={styles["section-fields"]}>
          <SelectField
            disabled={loading}
            label="Image"
            name="spec.template.image"
            value={draft.image}
            onChange={(event) => updateDraft({ image: event.target.value })}
          >
            <option value="">Choose an image</option>
            {agentImageOptions.map((image) => (
              <option key={image} value={image}>
                {image}
              </option>
            ))}
          </SelectField>

          <SelectField
            disabled={loading}
            label="Runtime"
            name="spec.template.runtime"
            value={draft.runtime}
            onChange={(event) =>
              updateDraft({ runtime: event.target.value as AgentRuntimeValue })
            }
          >
            <option value="">Unset</option>
            <option value="python">Python</option>
            <option value="node">Node</option>
            <option value="rust">Rust</option>
            <option value="custom">Custom</option>
          </SelectField>

          <TextField
            disabled={loading}
            label="Runtime class"
            name="spec.template.securityContext.runtimeClass"
            value={draft.runtimeClass}
            onChange={(event) =>
              updateDraft({ runtimeClass: event.target.value })
            }
          />

          <TextField
            disabled={loading}
            label="Seccomp profile path"
            name="spec.template.securityContext.seccompProfileLocalhostPath"
            value={draft.seccompProfile}
            onChange={(event) =>
              updateDraft({ seccompProfile: event.target.value })
            }
          />
        </div>
      </div>

      {/* Model section */}
      <div className={styles.section}>
        <p className={`state-eyebrow ${styles["section-legend"]}`}>Model</p>
        <div className={styles["section-fields"]}>
          <label className="field">
            <span>Catalog</span>
            <div className={formStyles["inline-actions"] ?? ""}>
              <Link href={workspaceRoutes.llm} className="secondary-button">
                Manage LLM catalog
              </Link>
              <Link href={workspaceRoutes.quotas} className="secondary-button">
                Shared quota
              </Link>
            </div>
          </label>
          <SelectField
            disabled={loading}
            label="Model profile"
            name="spec.template.model.profileRef"
            value={draft.modelProfileRef}
            onChange={(event) => applyProfile(event.target.value)}
          >
            <option value="">No profile</option>
            {modelProfiles.map((profile) => (
              <option key={profile.name} value={profile.name}>
                {profile.name} · {profile.provider} / {profile.modelName}
              </option>
            ))}
          </SelectField>

          <SelectField
            disabled={loading}
            label="Model provider"
            name="spec.template.model.provider"
            value={draft.modelProvider}
            onChange={(event) =>
              updateDraft({ modelProvider: event.target.value })
            }
          >
            <option value="">Choose provider</option>
            {providerOptions.map((provider) => (
              <option key={provider} value={provider}>
                {provider}
              </option>
            ))}
          </SelectField>

          <TextField
            disabled={loading}
            label="Model name"
            name="spec.template.model.name"
            value={draft.modelName}
            onChange={(event) => updateDraft({ modelName: event.target.value })}
          />

          <SelectField
            disabled={loading}
            label="Model secret ref"
            name="spec.template.model.secretRef"
            value={draft.modelSecretRef}
            onChange={(event) =>
              updateDraft({ modelSecretRef: event.target.value })
            }
          >
            <option value="">Cluster default</option>
            {secretRefs.map((secretRef) => (
              <option key={secretRef.name} value={secretRef.name}>
                {secretRef.name}
              </option>
            ))}
            {draft.modelSecretRef &&
            !secretRefs.some((item) => item.name === draft.modelSecretRef) ? (
              <option value={draft.modelSecretRef}>
                {draft.modelSecretRef}
              </option>
            ) : null}
          </SelectField>
        </div>
        <SectionNote>
          {selectedProfile
            ? `Profile ${selectedProfile.name} hydrates provider and model name. Secret ref can still be overridden per agent.`
            : "Pick a reusable model profile or enter provider and model fields directly."}
        </SectionNote>
        {draft.modelProvider ? (
          <div className={styles["provider-badge-row"]}>
            <span className={styles["provider-badge"]}>
              {providerIcon(draft.modelProvider)}
              {draft.modelProvider}
            </span>
          </div>
        ) : null}
      </div>

      {/* Resources section */}
      <div className={styles.section}>
        <p className={`state-eyebrow ${styles["section-legend"]}`}>Resources</p>
        <div className={styles["section-fields"]}>
          <SelectField
            disabled={loading}
            label="Resource profile"
            name="resourceProfile"
            value=""
            onChange={(event) => {
              if (event.target.value in resourceProfiles) {
                applyResourceProfile(
                  event.target.value as keyof typeof resourceProfiles,
                );
              }
            }}
          >
            <option value="">Keep current resources</option>
            <option value="tiny">Tiny</option>
            <option value="standard">Standard</option>
            <option value="heavy">Heavy</option>
          </SelectField>

          <details className={styles["full-width"]}>
            <summary>Advanced container resources</summary>
            <div className={formStyles["resource-editor-grid"]}>
              <TextareaField
                disabled={loading}
                label="Resource limits JSON"
                name="spec.template.resources.limits"
                rows={4}
                value={draft.limitsJson}
                onChange={(event) =>
                  updateDraft({ limitsJson: event.target.value })
                }
                afterControl={
                  <>
                    <SectionNote>Container limits JSON.</SectionNote>
                    <ErrorList
                      details={sectionErrors(
                        validationDetails,
                        "spec.template.resources",
                      )}
                    />
                  </>
                }
              />

              <TextareaField
                disabled={loading}
                label="Resource requests JSON"
                name="spec.template.resources.requests"
                rows={4}
                value={draft.requestsJson}
                onChange={(event) =>
                  updateDraft({ requestsJson: event.target.value })
                }
              />
            </div>
          </details>
        </div>
      </div>

      {/* Security & Sandbox section */}
      <div className={styles.section}>
        <p className={`state-eyebrow ${styles["section-legend"]}`}>
          Security &amp; Sandbox
        </p>
        <div className={styles["section-fields"]}>
          <SelectField
            disabled={loading}
            label="Sandbox level"
            name="spec.template.securityContext.sandboxLevel"
            value={draft.sandboxLevel}
            onChange={(event) =>
              updateDraft({
                sandboxLevel: event.target.value as SandboxLevelValue,
              })
            }
          >
            <option value="">Unset</option>
            <option value="none">None</option>
            <option value="basic">Basic</option>
            <option value="strict">Strict</option>
          </SelectField>
        </div>
        <div className={styles["runtime-identity-panel"]}>
          <div className={styles["runtime-identity-heading"]}>
            <strong>Runtime identity</strong>
            <span className="state-pill state-pill-info">Read-only</span>
          </div>
          <div className={styles["runtime-identity-grid"]}>
            <div className={styles["runtime-identity-item"]}>
              <span>ServiceAccount</span>
              <strong>{runtimeServiceAccount}</strong>
            </div>
            <div className={styles["runtime-identity-item"]}>
              <span>Role and binding</span>
              <strong>{runtimeServiceAccount}</strong>
            </div>
            <div className={styles["runtime-identity-item"]}>
              <span>Token automount</span>
              <strong>Scoped token mounted</strong>
            </div>
            <div className={styles["runtime-identity-item"]}>
              <span>Namespace scope</span>
              <strong>{runtimeNamespace}</strong>
            </div>
          </div>
          <SectionNote>
            Runtime RBAC is generated by the operator from this Agent name. The
            namespace Role can read and patch its own pod completion
            annotations, read ConfigMaps, and patch AgentTask status.
          </SectionNote>
        </div>
      </div>

      {/* Network egress section */}
      <div className={styles.section}>
        <p className={`state-eyebrow ${styles["section-legend"]}`}>
          Network Egress
        </p>
        <div className={styles["section-fields"]}>
          <div className={styles["full-width"]}>
            <TextareaField
              disabled={loading}
              label="Allowed provider paths"
              name="spec.template.securityContext.allowedEndpoints"
              rows={3}
              value={draft.allowedEndpoints}
              onChange={(event) =>
                updateDraft({ allowedEndpoints: event.target.value })
              }
              afterControl={<SectionNote>One path per line.</SectionNote>}
            />
            <div className={styles["preset-row"]}>
              {providerPathPresets.map((preset) => (
                <button
                  key={preset.value}
                  type="button"
                  className={styles["preset-chip"]}
                  disabled={loading}
                  onClick={() => appendProviderPath(preset.value)}
                >
                  + {preset.label}
                </button>
              ))}
            </div>
          </div>
        </div>
      </div>
    </>
  );
}
