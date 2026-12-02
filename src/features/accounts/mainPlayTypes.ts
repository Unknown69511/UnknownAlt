import type { MainTuning } from "../../bindings/MainTuning";

export type OverlayCorner = "topLeft" | "topRight" | "bottomLeft" | "bottomRight";
export type MainPlayOptions = { gaming: boolean; protection: boolean; overlay: boolean; corner: OverlayCorner };
export type MainGameProfile = { universeId: number; rootPlaceId: number; name: string; tuning: MainTuning; volume: number; muted: boolean };
export type MainPlayState = [MainPlayOptions, MainGameProfile[]];
