import { useMutation, useQueryClient } from "@tanstack/react-query";

import { apiRequest } from "../../lib/api";
import {
  llmSecretRefsQueryKey,
  modelProfilesQueryKey,
  type LlmSecretRef,
  type ModelProfile,
} from "./llmQueries";

export interface LlmSecretRefInput {
  name: string;
  provider: string;
  namespace: string;
  secretName: string;
  description: string | null;
}

export interface ModelProfileInput {
  name: string;
  provider: string;
  modelName: string;
  defaultSecretRef: string | null;
  description: string | null;
}

export function useUpsertLlmSecretRefMutation(companyId: string) {
  const queryClient = useQueryClient();

  return useMutation({
    mutationFn: async (input: LlmSecretRefInput) =>
      apiRequest<LlmSecretRef>(
        `/llm/secret-refs/${encodeURIComponent(input.name)}`,
        {
          method: "PUT",
          body: input,
        },
      ),
    onSuccess: async () => {
      await queryClient.invalidateQueries({
        queryKey: llmSecretRefsQueryKey(companyId),
      });
    },
  });
}

export function useDeleteLlmSecretRefMutation(companyId: string) {
  const queryClient = useQueryClient();

  return useMutation({
    mutationFn: async (name: string) =>
      apiRequest<void>(`/llm/secret-refs/${encodeURIComponent(name)}`, {
        method: "DELETE",
      }),
    onSuccess: async () => {
      await queryClient.invalidateQueries({
        queryKey: llmSecretRefsQueryKey(companyId),
      });
      await queryClient.invalidateQueries({
        queryKey: modelProfilesQueryKey(companyId),
      });
    },
  });
}

export function useUpsertModelProfileMutation(companyId: string) {
  const queryClient = useQueryClient();

  return useMutation({
    mutationFn: async (input: ModelProfileInput) =>
      apiRequest<ModelProfile>(
        `/llm/model-profiles/${encodeURIComponent(input.name)}`,
        {
          method: "PUT",
          body: input,
        },
      ),
    onSuccess: async () => {
      await queryClient.invalidateQueries({
        queryKey: modelProfilesQueryKey(companyId),
      });
    },
  });
}

export function useDeleteModelProfileMutation(companyId: string) {
  const queryClient = useQueryClient();

  return useMutation({
    mutationFn: async (name: string) =>
      apiRequest<void>(`/llm/model-profiles/${encodeURIComponent(name)}`, {
        method: "DELETE",
      }),
    onSuccess: async () => {
      await queryClient.invalidateQueries({
        queryKey: modelProfilesQueryKey(companyId),
      });
    },
  });
}
