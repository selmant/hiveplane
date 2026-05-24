export type MarketingPlan = {
  id: "launch" | "growth" | "scale";
  name: string;
  priceLabel: string;
  description: string;
  highlights: string[];
  featured?: boolean;
};

export const marketingPlans: MarketingPlan[] = [
  {
    id: "launch",
    name: "Launch",
    priceLabel: "$29/mo",
    description:
      "A measured starting point for teams moving cluster operations out of chat.",
    highlights: [
      "One control-plane workspace",
      "Resource history and audit feed",
      "Foundational approval gates",
    ],
  },
  {
    id: "growth",
    name: "Growth",
    priceLabel: "$99/mo",
    description:
      "The operating cadence for teams that want policy, visibility, and faster review loops.",
    highlights: [
      "Expanded quota controls",
      "Bootstrap and connector workflows",
      "Hosted LLM catalog management",
    ],
    featured: true,
  },
  {
    id: "scale",
    name: "Scale",
    priceLabel: "$249/mo",
    description:
      "A higher-trust lane for heavier runtime oversight and multi-team coordination.",
    highlights: [
      "Deeper governance surfaces",
      "Approval and audit discipline",
      "Priority onboarding support",
    ],
  },
];

export const homepageCopy = {
  eyebrow: "Governed agent execution",
  heroTitle:
    "Kubernetes-native control for agents that need approvals, policy, and runtime evidence.",
  heroBody:
    "Hiveplane connects agent resources, task approvals, audit events, quotas, and runtime history so platform teams can see what was requested, what ran, and what it cost.",
  trustPoints: [
    "Opinionated control plane for Kubernetes-hosted agent operations",
    "Audit, history, quota, and approval surfaces under one authenticated workspace",
    "Hosted billing handoff with plan-led onboarding rather than a dead-end login splash",
  ],
  productNotes: [
    "Operate resources, manifests, bootstrap workflows, and approval checkpoints from a single signed-in workspace.",
    "Keep the read path visible for cluster registration, execution history, audit evidence, and quota enforcement.",
    "Bring new companies in through a self-serve registration flow that immediately hands off to billing.",
  ],
  about:
    "Hiveplane is designed for platform teams that need governed agent execution inside Kubernetes: clear ownership, explicit approvals, and evidence for what changed, when, and under which policy.",
  faq: [
    {
      question: "What happens after registration?",
      answer:
        "The owner session starts immediately. If billing is enabled, the selected plan continues into Iyzico hosted checkout; otherwise the company lands in the dashboard.",
    },
    {
      question: "Can existing customers still sign in directly?",
      answer:
        "Yes. Existing owner sessions continue through `/login`, and successful sign-in now lands on `/dashboard`.",
    },
    {
      question: "Do protected workspace routes stay private?",
      answer:
        "Yes. Resources, bootstrap, history, audit, approvals, quotas, and LLM views remain behind the owner session.",
    },
  ],
  contactEmail: "operators@example.test",
};
