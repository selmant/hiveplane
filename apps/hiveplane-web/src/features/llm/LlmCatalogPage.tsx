import { useState, type FormEvent } from "react";
import { Link } from "wouter";
import { workspaceRoutes } from "../../lib/routes";

import {
  useDeleteLlmSecretRefMutation,
  useDeleteModelProfileMutation,
  useUpsertLlmSecretRefMutation,
  useUpsertModelProfileMutation,
} from "./llmMutations";
import { useLlmSecretRefs, useModelProfiles } from "./llmQueries";
import styles from "./LlmCatalogPage.module.css";
import {
  IconAnthropic,
  IconGenericProvider,
  IconGoogle,
  IconOllama,
  IconOpenAI,
} from "../resources/icons";

interface SecretRefDraft {
  name: string;
  provider: string;
  namespace: string;
  secretName: string;
  description: string;
}

interface ModelProfileDraft {
  name: string;
  provider: string;
  modelName: string;
  defaultSecretRef: string;
  description: string;
}

const emptySecretRef: SecretRefDraft = {
  name: "",
  provider: "openai",
  namespace: "default",
  secretName: "",
  description: "",
};

const emptyModelProfile: ModelProfileDraft = {
  name: "",
  provider: "openai",
  modelName: "",
  defaultSecretRef: "",
  description: "",
};

const providerPresets = [
  {
    provider: "openai",
    title: "OpenAI",
    secretRef: "openai-credentials",
    profile: "gpt-5-standard",
    modelName: "gpt-5",
    description: "General-purpose high-capability default.",
  },
  {
    provider: "anthropic",
    title: "Anthropic",
    secretRef: "anthropic-credentials",
    profile: "claude-sonnet",
    modelName: "claude-3-7-sonnet-latest",
    description: "Strong reasoning and long-context writing.",
  },
  {
    provider: "google",
    title: "Google",
    secretRef: "google-credentials",
    profile: "gemini-flash",
    modelName: "gemini-2.0-flash",
    description: "Fast multimodal and budget-friendly lane.",
  },
  {
    provider: "ollama",
    title: "Ollama",
    secretRef: "ollama-local",
    profile: "llama3-local",
    modelName: "llama3",
    description: "Local model path for private cluster setups.",
  },
] as const;

function providerIcon(provider: string) {
  switch (provider) {
    case "openai":
      return <IconOpenAI />;
    case "anthropic":
      return <IconAnthropic />;
    case "google":
      return <IconGoogle />;
    case "ollama":
      return <IconOllama />;
    default:
      return <IconGenericProvider />;
  }
}

export function LlmCatalogPage({ companyId }: { companyId: string }) {
  const secretRefsQuery = useLlmSecretRefs(companyId);
  const profilesQuery = useModelProfiles(companyId);
  const upsertSecretRef = useUpsertLlmSecretRefMutation(companyId);
  const deleteSecretRef = useDeleteLlmSecretRefMutation(companyId);
  const upsertModelProfile = useUpsertModelProfileMutation(companyId);
  const deleteModelProfile = useDeleteModelProfileMutation(companyId);
  const [secretDraft, setSecretDraft] =
    useState<SecretRefDraft>(emptySecretRef);
  const [profileDraft, setProfileDraft] =
    useState<ModelProfileDraft>(emptyModelProfile);
  const [feedback, setFeedback] = useState<string | null>(null);

  const secretRefs = secretRefsQuery.data ?? [];
  const profiles = profilesQuery.data ?? [];

  async function submitSecretRef(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setFeedback(null);
    const result = await upsertSecretRef.mutateAsync({
      ...secretDraft,
      description: secretDraft.description.trim() || null,
    });
    setFeedback(`Saved secret ref ${result.name}.`);
    setSecretDraft(emptySecretRef);
  }

  async function submitModelProfile(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setFeedback(null);
    const result = await upsertModelProfile.mutateAsync({
      ...profileDraft,
      defaultSecretRef: profileDraft.defaultSecretRef.trim() || null,
      description: profileDraft.description.trim() || null,
    });
    setFeedback(`Saved model profile ${result.name}.`);
    setProfileDraft(emptyModelProfile);
  }

  return (
    <section className={styles.page}>
      <div className={`workspace-card ${styles.hero}`}>
        <div className="card-heading">
          <div>
            <p className="state-eyebrow">Starter catalog</p>
            <h3>Fast-track the four common providers.</h3>
          </div>
          <Link
            href={`${workspaceRoutes.resources}?kind=Agent&mode=create`}
            className="secondary-button"
          >
            Create agent
          </Link>
        </div>
        <div className={styles.presetGrid}>
          {providerPresets.map((preset) => (
            <button
              key={preset.provider}
              type="button"
              className={styles.presetCard}
              onClick={() => {
                setSecretDraft({
                  name: preset.secretRef,
                  provider: preset.provider,
                  namespace: "default",
                  secretName: preset.secretRef,
                  description: `${preset.title} provider secret reference`,
                });
                setProfileDraft({
                  name: preset.profile,
                  provider: preset.provider,
                  modelName: preset.modelName,
                  defaultSecretRef: preset.secretRef,
                  description: `${preset.title} default profile`,
                });
              }}
            >
              <span className={styles.presetHead}>
                <span className={styles.providerGlyph}>
                  {providerIcon(preset.provider)}
                </span>
                <strong>{preset.title}</strong>
              </span>
              <span className="card-copy">{preset.description}</span>
            </button>
          ))}
        </div>
      </div>

      {feedback ? <p className="workspace-badge">{feedback}</p> : null}

      <div className="workspace-card">
        <div className="card-heading">
          <div>
            <p className="state-eyebrow">Secret refs</p>
            <h3>Hosted references to Kubernetes LLM secrets</h3>
          </div>
        </div>
        <form
          className={styles.form}
          onSubmit={(event) => void submitSecretRef(event)}
        >
          <label className="field">
            <span>Name</span>
            <input
              value={secretDraft.name}
              onChange={(event) =>
                setSecretDraft((current) => ({
                  ...current,
                  name: event.target.value,
                }))
              }
            />
          </label>
          <label className="field">
            <span>Provider</span>
            <input
              list="provider-presets-list"
              value={secretDraft.provider}
              onChange={(event) =>
                setSecretDraft((current) => ({
                  ...current,
                  provider: event.target.value,
                }))
              }
            />
            <datalist id="provider-presets-list">
              <option value="openai">OpenAI</option>
              <option value="anthropic">Anthropic</option>
              <option value="google">Google</option>
              <option value="ollama">Ollama</option>
            </datalist>
          </label>
          <label className="field">
            <span>Namespace</span>
            <input
              value={secretDraft.namespace}
              onChange={(event) =>
                setSecretDraft((current) => ({
                  ...current,
                  namespace: event.target.value,
                }))
              }
            />
          </label>
          <label className="field">
            <span>Secret name</span>
            <input
              value={secretDraft.secretName}
              onChange={(event) =>
                setSecretDraft((current) => ({
                  ...current,
                  secretName: event.target.value,
                }))
              }
            />
          </label>
          <label className="field">
            <span>Description</span>
            <input
              value={secretDraft.description}
              onChange={(event) =>
                setSecretDraft((current) => ({
                  ...current,
                  description: event.target.value,
                }))
              }
            />
          </label>
          <button
            className="primary-button"
            type="submit"
            disabled={upsertSecretRef.isPending}
          >
            {upsertSecretRef.isPending ? "Saving..." : "Save secret ref"}
          </button>
        </form>
        <div className={styles.list}>
          {secretRefs.map((item) => (
            <div key={item.name} className="workspace-card">
              <div className={styles.identity}>
                <span className={styles.providerGlyph}>
                  {providerIcon(item.provider)}
                </span>
                <strong>{item.name}</strong>
              </div>
              <p className="card-copy">
                {item.provider} · {item.namespace}/{item.secretName}
              </p>
              <div className={styles.actions}>
                <button
                  type="button"
                  className="secondary-button"
                  onClick={() =>
                    setSecretDraft({
                      name: item.name,
                      provider: item.provider,
                      namespace: item.namespace,
                      secretName: item.secretName,
                      description: item.description ?? "",
                    })
                  }
                >
                  Edit
                </button>
                <button
                  type="button"
                  className="secondary-button"
                  onClick={() => void deleteSecretRef.mutateAsync(item.name)}
                >
                  Delete
                </button>
              </div>
            </div>
          ))}
        </div>
      </div>

      <div className="workspace-card">
        <div className="card-heading">
          <div>
            <p className="state-eyebrow">Model profiles</p>
            <h3>Reusable provider and model presets for agents</h3>
          </div>
        </div>
        <form
          className={styles.form}
          onSubmit={(event) => void submitModelProfile(event)}
        >
          <label className="field">
            <span>Name</span>
            <input
              value={profileDraft.name}
              onChange={(event) =>
                setProfileDraft((current) => ({
                  ...current,
                  name: event.target.value,
                }))
              }
            />
          </label>
          <label className="field">
            <span>Provider</span>
            <input
              list="provider-presets-list"
              value={profileDraft.provider}
              onChange={(event) =>
                setProfileDraft((current) => ({
                  ...current,
                  provider: event.target.value,
                }))
              }
            />
          </label>
          <label className="field">
            <span>Model name</span>
            <input
              value={profileDraft.modelName}
              onChange={(event) =>
                setProfileDraft((current) => ({
                  ...current,
                  modelName: event.target.value,
                }))
              }
            />
          </label>
          <label className="field">
            <span>Default secret ref</span>
            <select
              value={profileDraft.defaultSecretRef}
              onChange={(event) =>
                setProfileDraft((current) => ({
                  ...current,
                  defaultSecretRef: event.target.value,
                }))
              }
            >
              <option value="">None</option>
              {secretRefs.map((item) => (
                <option key={item.name} value={item.name}>
                  {item.name}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>Description</span>
            <input
              value={profileDraft.description}
              onChange={(event) =>
                setProfileDraft((current) => ({
                  ...current,
                  description: event.target.value,
                }))
              }
            />
          </label>
          <button
            className="primary-button"
            type="submit"
            disabled={upsertModelProfile.isPending}
          >
            {upsertModelProfile.isPending ? "Saving..." : "Save model profile"}
          </button>
        </form>
        <div className={styles.list}>
          {profiles.map((item) => (
            <div key={item.name} className="workspace-card">
              <div className={styles.identity}>
                <span className={styles.providerGlyph}>
                  {providerIcon(item.provider)}
                </span>
                <strong>{item.name}</strong>
              </div>
              <p className="card-copy">
                {item.provider} · {item.modelName}
                {item.defaultSecretRef
                  ? ` · secret ${item.defaultSecretRef}`
                  : ""}
              </p>
              <div className={styles.actions}>
                <button
                  type="button"
                  className="secondary-button"
                  onClick={() =>
                    setProfileDraft({
                      name: item.name,
                      provider: item.provider,
                      modelName: item.modelName,
                      defaultSecretRef: item.defaultSecretRef ?? "",
                      description: item.description ?? "",
                    })
                  }
                >
                  Edit
                </button>
                <button
                  type="button"
                  className="secondary-button"
                  onClick={() => void deleteModelProfile.mutateAsync(item.name)}
                >
                  Delete
                </button>
              </div>
            </div>
          ))}
        </div>
      </div>
    </section>
  );
}
