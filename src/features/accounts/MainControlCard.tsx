import type { ReactNode } from "react";
import { Icon, type IconName } from "../../ui/Icon";

export function MainControlCard({ icon, title, description, action, children }: {
  icon: IconName; title: string; description?: string; action?: ReactNode; children?: ReactNode;
}) {
  return <section aria-label={title} className="panel min-w-0 flex flex-col gap-3 p-4">
    <header className="flex items-start gap-3">
      <span className="well rounded-lg size-8 shrink-0 grid place-items-center text-accent"><Icon name={icon} size={18} /></span>
      <div className="flex-1 min-w-0 self-center">
        <h2 className="section-title">{title}</h2>
        {description && <p className="mt-1 text-sm text-fg-2">{description}</p>}
      </div>
      {action}
    </header>
    {children}
  </section>;
}
