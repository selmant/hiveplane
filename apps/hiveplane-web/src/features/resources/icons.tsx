import { Check, Cpu, Edit, Eye, Pause, Play, Trash2, X } from "lucide-react";
import { SiAnthropic, SiGoogle, SiOllama, SiOpenai } from "react-icons/si";

// Map Lucide icons to the existing export names
export const IconEdit = Edit;
export const IconEye = Eye;
export const IconPause = Pause;
export const IconPlay = Play;
export const IconTrash = Trash2;
export const IconCheck = Check;
export const IconX = X;
export const IconGenericProvider = Cpu;

// Map react-icons/si components directly
export function IconOpenAI() {
  return <SiOpenai />;
}

export function IconAnthropic() {
  return <SiAnthropic />;
}

export function IconGoogle() {
  // Google logo is multi-colored in brand guidelines, but react-icons/si provides the monotone path.
  // We'll use the monotone path with the official Google blue.
  return <SiGoogle color="#4285F4" />;
}

export function IconOllama() {
  return <SiOllama />;
}
