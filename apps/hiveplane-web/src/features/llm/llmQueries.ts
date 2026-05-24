import { useQuery } from "@tanstack/react-query";

import { apiRequest } from "../../lib/api";

export interface LlmSecretRef {
  name: string;
  provider: string;
  namespace: string;
  secretName: string;
  description: string | null;
}

export interface ModelProfile {
  name: string;
  provider: string;
  modelName: string;
  defaultSecretRef: string | null;
  description: string | null;
}

interface SecretRefCollection {
  items: LlmSecretRef[];
}

interface ModelProfileCollection {
  items: ModelProfile[];
}

export function llmSecretRefsQueryKey(
  companyId: string,
): readonly ["llm-secret-refs", string] {
  return ["llm-secret-refs", companyId];
}

export function modelProfilesQueryKey(
  companyId: string,
): readonly ["model-profiles", string] {
  return ["model-profiles", companyId];
}

export function useLlmSecretRefs(companyId: string) {
  return useQuery({
    queryKey: llmSecretRefsQueryKey(companyId),
    queryFn: async () => {
      const response =
        await apiRequest<SecretRefCollection>("/llm/secret-refs");
      return response.items;
    },
  });
}

export function useModelProfiles(companyId: string) {
  return useQuery({
    queryKey: modelProfilesQueryKey(companyId),
    queryFn: async () => {
      const response = await apiRequest<ModelProfileCollection>(
        "/llm/model-profiles",
      );
      return response.items;
    },
  });
}
