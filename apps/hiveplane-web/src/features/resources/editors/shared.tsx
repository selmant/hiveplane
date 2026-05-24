import type {
  InputHTMLAttributes,
  ReactNode,
  SelectHTMLAttributes,
  TextareaHTMLAttributes,
} from "react";
import styles from "../ResourceEditorForm.module.css";

export type AgentRuntimeValue = "python" | "node" | "rust" | "custom" | "";
export type SandboxLevelValue = "none" | "basic" | "strict" | "";

export interface BaseDraft {
  namespace: string;
  name: string;
}

export interface AgentDraft extends BaseDraft {
  kind: "Agent";
  image: string;
  runtime: AgentRuntimeValue;
  modelProfileRef: string;
  modelProvider: string;
  modelName: string;
  modelSecretRef: string;
  limitsJson: string;
  requestsJson: string;
  sandboxLevel: SandboxLevelValue;
  allowedEndpoints: string;
  runtimeClass: string;
  seccompProfile: string;
}

export interface AgentTaskDraft extends BaseDraft {
  kind: "AgentTask";
  agentRef: string;
  prompt: string;
  configMapRef: string;
  timeout: string;
  retries: string;
  approvalRequired: boolean;
  approvers: string;
  approvalTimeout: string;
}

export type ResourceDraftState = AgentDraft | AgentTaskDraft;

export interface ValidationDetail {
  field: string;
  message: string;
}

export function sectionErrors(
  errors: ValidationDetail[],
  prefix: string,
): string[] {
  return errors
    .filter(
      (item) =>
        item.field === prefix ||
        item.field.startsWith(`${prefix}.`) ||
        item.field.startsWith(`${prefix}[`),
    )
    .map((item) => `${item.field}: ${item.message}`);
}

export function ErrorList({ details }: { details: string[] }) {
  if (details.length === 0) {
    return null;
  }

  return (
    <ul className="form-error-list">
      {details.map((item) => (
        <li key={item}>{item}</li>
      ))}
    </ul>
  );
}

export function SectionNote({ children }: { children: string }) {
  return <p className={styles["resource-section-note"]}>{children}</p>;
}

interface BaseFieldProps {
  label: string;
  className?: string;
  afterControl?: ReactNode;
}

export type TextFieldProps = BaseFieldProps &
  InputHTMLAttributes<HTMLInputElement>;

export function TextField({
  label,
  className,
  afterControl,
  ...inputProps
}: TextFieldProps) {
  return (
    <label className={className ? `field ${className}` : "field"}>
      <span>{label}</span>
      <input {...inputProps} />
      {afterControl}
    </label>
  );
}

export function CheckboxField({
  label,
  className,
  afterControl,
  ...inputProps
}: TextFieldProps) {
  return (
    <label className={className ? `field ${className}` : "field"}>
      <span>{label}</span>
      <input type="checkbox" {...inputProps} />
      {afterControl}
    </label>
  );
}

export type TextareaFieldProps = BaseFieldProps &
  TextareaHTMLAttributes<HTMLTextAreaElement>;

export function TextareaField({
  label,
  className,
  afterControl,
  ...textareaProps
}: TextareaFieldProps) {
  return (
    <label className={className ? `field ${className}` : "field"}>
      <span>{label}</span>
      <textarea {...textareaProps} />
      {afterControl}
    </label>
  );
}

export type SelectFieldProps = BaseFieldProps &
  SelectHTMLAttributes<HTMLSelectElement> & {
    children: ReactNode;
  };

export function SelectField({
  label,
  className,
  afterControl,
  children,
  ...selectProps
}: SelectFieldProps) {
  return (
    <label className={className ? `field ${className}` : "field"}>
      <span>{label}</span>
      <select {...selectProps}>{children}</select>
      {afterControl}
    </label>
  );
}
