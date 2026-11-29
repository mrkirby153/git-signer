import { Link, useRouterState } from '@tanstack/react-router'
import { Bot, LayoutDashboard, ScrollText, Settings2, ShieldCheck, Wrench } from 'lucide-react'
import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarGroup,
  SidebarGroupContent,
  SidebarHeader,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
} from '@/components/ui/sidebar'
import { useBrokerState } from '@/lib/api'
import { shortNode } from '@/lib/format'

const nav = [
  { to: '/', label: 'Overview', icon: LayoutDashboard },
  { to: '/audit', label: 'Audit log', icon: ScrollText },
  { to: '/agents', label: 'Agents', icon: Bot },
  { to: '/setup', label: 'Agent setup', icon: Wrench },
  { to: '/config', label: 'Config', icon: Settings2 },
] as const

export function AppSidebar() {
  const pathname = useRouterState({ select: (s) => s.location.pathname })
  const { data } = useBrokerState()

  return (
    <Sidebar collapsible="icon">
      <SidebarHeader>
        <SidebarMenu>
          <SidebarMenuItem>
            <SidebarMenuButton size="lg" asChild>
              <Link to="/">
                <div className="flex aspect-square size-8 items-center justify-center rounded-lg bg-signed text-white">
                  <ShieldCheck className="size-4" />
                </div>
                <div className="grid flex-1 text-left text-sm leading-tight">
                  <span className="truncate font-semibold">git-signer</span>
                  <span className="truncate text-xs text-muted-foreground">
                    {data ? data.broker.listen : 'signing broker'}
                  </span>
                </div>
              </Link>
            </SidebarMenuButton>
          </SidebarMenuItem>
        </SidebarMenu>
      </SidebarHeader>
      <SidebarContent>
        <SidebarGroup>
          <SidebarGroupContent>
            <SidebarMenu>
              {nav.map((item) => (
                <SidebarMenuItem key={item.to}>
                  <SidebarMenuButton
                    asChild
                    tooltip={item.label}
                    isActive={item.to === '/' ? pathname === '/' : pathname.startsWith(item.to)}
                  >
                    <Link to={item.to}>
                      <item.icon />
                      <span>{item.label}</span>
                    </Link>
                  </SidebarMenuButton>
                </SidebarMenuItem>
              ))}
            </SidebarMenu>
          </SidebarGroupContent>
        </SidebarGroup>
      </SidebarContent>
      {data && (
        <SidebarFooter>
          <div className="truncate px-2 text-xs text-muted-foreground group-data-[collapsible=icon]:hidden">
            Signed in as {data.me.login ?? shortNode(data.me.node)}
          </div>
        </SidebarFooter>
      )}
    </Sidebar>
  )
}
