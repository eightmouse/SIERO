/** What recorded teams bring for a raid, in player words. The engine names each trait "kind/detail". */
const NEED: Record<string, string> = {
  cleanse: "Cleanse", veil: "Veil", debuff_res: "Debuff res. up", dispel_guard: "Dispel protection", dispel: "Dispel",
  heal: "Heal", regen: "Regen", shield: "Shield", damage_cut: "DMG cut", dodge: "Dodge", cover: "Cover", def_buff: "DEF up",
  delay: "Delay", def_down: "DEF down", atk_down: "ATK down", multiattack_down: "DA/TA down", debuff_res_down: "Debuff res. down",
  atk_buff: "ATK up", multiattack_buff: "DA/TA up", echo_buff: "Bonus DMG up", cap_buff: "DMG cap up", ca_buff: "C.A. up",
  charge_bar: "Charge bar", charge_gain: "Charge gain", supplemental: "Supplemental", amplify: "Amplify", crit_buff: "Crit up",
  double_strike: "Double strike", cooldown: "Cooldowns", ca_reactivation: "C.A. reactivation", drain: "Drain", armored: "Armored",
  other_debuff: "Other debuffs",
};
export function needName(trait: string): string {
  const kind = trait.split("/")[0];
  return NEED[kind] ?? kind.replace(/_/g, " ").replace(/^./, (c) => c.toUpperCase());
}
