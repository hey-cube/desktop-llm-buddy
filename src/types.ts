export type Phase = "idle" | "listening" | "thinking" | "speaking";

export interface Settings {
  volume: number;
  scale: number;
  always_on_top: boolean;
  character_dir: string | null;
  first_person: string;
  address: string;
}

export interface BuddyState {
  phase: Phase;
  caption: string;
  seq: number;
}

export interface CharacterImages {
  idle: string;
  talk: string;
}
