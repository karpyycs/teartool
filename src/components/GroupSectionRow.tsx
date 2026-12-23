import type { GroupSection } from '../instances';

interface GroupSectionRowProps {
  section: GroupSection;
  onToggle: (groupName: string) => void;
}

export function GroupSectionRow({ section, onToggle }: GroupSectionRowProps) {
  const isExpanded = !section.collapsed;

  return (
    <section className="w-full flex flex-col gap-[16px]" data-testid={`section-${section.name}`}>
      <button
        type="button"
        data-testid={`group-${section.name}`}
        aria-label={section.name}
        aria-expanded={isExpanded}
        onClick={() => onToggle(section.name)}
        className="group w-full h-[24px] flex items-center gap-[4px] text-left cursor-pointer select-none focus-visible:outline-1 focus-visible:outline-white/30 rounded-[4px]"
      >
        {/* Preserve the original divider movement: the arrow slot widens slightly when expanded, so the flexible rule shortens with it. */}
        <span
          aria-hidden="true"
          className={`inline-flex items-center justify-center h-[14px] shrink-0 text-[13px] font-semibold leading-none text-[#737373] transition-[width,transform] duration-[180ms] ease-in-out ${
            isExpanded ? 'w-[11px] rotate-90' : 'w-[8px] rotate-0'
          }`}
        >
          <span className="-translate-y-[0.5px]">›</span>
        </span>
        <span className="text-[12.5px] font-medium leading-none text-[#8A8A8A] whitespace-nowrap shrink-0">
          {section.name}
        </span>
        <span aria-hidden="true" className="flex-1 h-px bg-white/[0.08]" />
      </button>

      {isExpanded && section.instances.length > 0 && (
        <ul
          data-testid={`instances-${section.name}`}
          className="w-full px-[18px] max-[640px]:px-[10px] m-0 list-none flex flex-col gap-[6px] tear-instance-enter"
        >
          {section.instances.map((instance) => (
            <li
              key={instance.id}
              data-testid={`instance-${instance.id}`}
              className="w-full h-[30px] flex items-center px-[10px] rounded-[6px] bg-white/[0.035] hover:bg-white/[0.06] transition-colors duration-150"
            >
              <span className="text-[12.5px] font-normal leading-none text-[#B8B8B8] truncate">
                {instance.name}
              </span>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
