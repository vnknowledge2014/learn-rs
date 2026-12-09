import type { SkillDefinition } from '../types';
import { DIAGRAM_DESIGN_SKILL } from './diagramDesignSkill';
import { GRILL_ME_SKILL } from './grillMeSkill';
import { SITE_KNOWLEDGE_SKILL } from './siteKnowledgeSkill';
import { STE100_SKILL } from './ste100Skill';
import { TECH_ME_SKILL } from './techMeSkill';

export const SKILLS: SkillDefinition[] = [
  SITE_KNOWLEDGE_SKILL,
  STE100_SKILL,
  GRILL_ME_SKILL,
  TECH_ME_SKILL,
  DIAGRAM_DESIGN_SKILL,
];

export function getSkillById(id: string): SkillDefinition | undefined {
  return SKILLS.find((s) => s.id === id);
}

export function selectSkillsForPrompt(userText: string, enabledSkillIds: string[]): SkillDefinition[] {
  const lower = userText.toLowerCase();
  const enabledSet = new Set(enabledSkillIds);
  const selected: SkillDefinition[] = [];

  for (const skill of SKILLS) {
    if (skill.id !== 'site-curriculum' && !enabledSet.has(skill.id)) continue;
    if (skill.alwaysAttach) {
      selected.push(skill);
      continue;
    }
    if (skill.triggers.some((t) => lower.includes(t))) {
      selected.push(skill);
    }
  }

  return selected;
}
