import type { Dispatch, SetStateAction } from "react";

import {
  resourceIdentityKey,
  resourceKinds,
  useResourceCollections,
} from "../resourceQueries";
import {
  CheckboxField,
  SelectField,
  TextField,
  TextareaField,
  type AgentTaskDraft,
  type ResourceDraftState,
} from "./shared";
import styles from "./AgentEditor.module.css";

interface AgentTaskEditorProps {
  companyId: string;
  draft: AgentTaskDraft;
  loading: boolean;
  setDraft: Dispatch<SetStateAction<ResourceDraftState>>;
}

export function AgentTaskEditor({
  companyId,
  draft,
  loading,
  setDraft,
}: AgentTaskEditorProps) {
  const resourceQueries = useResourceCollections(companyId);
  const agentKindIndex = resourceKinds.findIndex((k) => k.kind === "Agent");
  const agentQuery = resourceQueries[agentKindIndex];
  const agents = agentQuery?.data?.items ?? [];

  const updateDraft = (patch: Partial<AgentTaskDraft>) => {
    setDraft((current) => ({
      ...(current as AgentTaskDraft),
      ...patch,
    }));
  };

  return (
    <>
      {/* Target section */}
      <div className={styles.section}>
        <p className={`state-eyebrow ${styles["section-legend"]}`}>Target</p>
        <div className={styles["section-fields"]}>
          <SelectField
            disabled={loading}
            label="Agent ref"
            name="spec.agentRef"
            value={draft.agentRef}
            onChange={(event) => updateDraft({ agentRef: event.target.value })}
          >
            <option value="">Choose Agent</option>
            {agents.map((agent) => (
              <option key={resourceIdentityKey(agent)} value={agent.name}>
                {agent.namespace}/{agent.name}
              </option>
            ))}
            {draft.agentRef &&
            !agents.some((agent) => agent.name === draft.agentRef) ? (
              <option value={draft.agentRef}>{draft.agentRef}</option>
            ) : null}
          </SelectField>
        </div>
      </div>

      {/* Prompt & input section */}
      <div className={styles.section}>
        <p className={`state-eyebrow ${styles["section-legend"]}`}>Input</p>
        <div className={styles["section-fields"]}>
          <TextareaField
            className={styles["full-width"]}
            disabled={loading}
            label="Prompt"
            name="spec.input.prompt"
            rows={5}
            value={draft.prompt}
            onChange={(event) => updateDraft({ prompt: event.target.value })}
          />

          <TextField
            disabled={loading}
            label="ConfigMap ref"
            name="spec.input.configMapRef"
            value={draft.configMapRef}
            onChange={(event) =>
              updateDraft({ configMapRef: event.target.value })
            }
          />
        </div>
      </div>

      {/* Schedule section */}
      <div className={styles.section}>
        <p className={`state-eyebrow ${styles["section-legend"]}`}>Schedule</p>
        <div className={styles["section-fields"]}>
          <TextField
            disabled={loading}
            label="Timeout"
            name="spec.timeout"
            value={draft.timeout}
            onChange={(event) => updateDraft({ timeout: event.target.value })}
          />

          <TextField
            disabled={loading}
            inputMode="numeric"
            label="Retries"
            min="0"
            name="spec.retries"
            step="1"
            type="number"
            value={draft.retries}
            onChange={(event) => updateDraft({ retries: event.target.value })}
          />
        </div>
      </div>

      {/* Approvals section */}
      <div className={styles.section}>
        <p className={`state-eyebrow ${styles["section-legend"]}`}>Approvals</p>
        <div className={styles["section-fields"]}>
          <CheckboxField
            className={styles["full-width"]}
            disabled={loading}
            label="Require human approval before execution"
            name="spec.approval.required"
            checked={draft.approvalRequired}
            onChange={(event) =>
              updateDraft({ approvalRequired: event.target.checked })
            }
          />

          <TextareaField
            className={styles["full-width"]}
            disabled={loading}
            label="Approvers"
            name="spec.approval.approvers"
            rows={3}
            value={draft.approvers}
            onChange={(event) => updateDraft({ approvers: event.target.value })}
          />

          <TextField
            disabled={loading}
            label="Approval timeout"
            name="spec.approval.timeout"
            value={draft.approvalTimeout}
            onChange={(event) =>
              updateDraft({ approvalTimeout: event.target.value })
            }
          />
        </div>
      </div>
    </>
  );
}
