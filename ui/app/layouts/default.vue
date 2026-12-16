<template>
    <div class="h-dvh flex flex-col bg-white text-gray-800">
        <header class="h-14 shrink-0 flex items-center gap-3 px-4 bg-primary text-white">
            <AppIcon name="cloud" class="w-7 h-7" />
            <span class="text-lg font-semibold">Cooldsync</span>
            <div class="flex-1" />

            <div ref="menuRoot" class="relative">
                <button
                    class="w-9 h-9 rounded-full bg-white/20 hover:bg-white/30 flex items-center justify-center font-semibold uppercase"
                    @click="menuOpen = !menuOpen">
                    {{ me?.username?.[0] }}
                </button>
                <div v-if="menuOpen"
                    class="absolute right-0 mt-2 w-60 py-2 z-40 bg-white text-gray-800 rounded-xl shadow-lg ring-1 ring-black/5">
                    <div class="px-4 py-2 border-b border-gray-100">
                        <p class="font-medium truncate">{{ me?.username }}</p>
                        <p class="text-sm text-gray-500 truncate">{{ me?.email }}</p>
                    </div>
                    <button class="w-full flex items-center gap-3 px-4 py-2 text-left hover:bg-gray-100"
                        @click="logout">
                        <AppIcon name="logout" class="w-5 h-5 text-gray-500" />
                        Log out
                    </button>
                </div>
            </div>
        </header>

        <div class="flex-1 min-h-0 flex flex-col md:flex-row">
            <nav
                class="shrink-0 md:w-64 flex md:flex-col gap-1 p-2 overflow-x-auto border-b md:border-b-0 md:border-r border-gray-200">
                <NuxtLink v-for="item in items" :key="item.to" :to="item.to"
                    class="flex items-center gap-3 px-3 h-11 rounded-full whitespace-nowrap"
                    :class="route.path === item.to ? 'bg-primary-light text-primary font-medium' : 'text-gray-700 hover:bg-gray-100'">
                    <AppIcon :name="item.icon" class="w-5 h-5" />
                    {{ item.label }}
                </NuxtLink>
            </nav>

            <main class="flex-1 min-w-0 overflow-y-auto">
                <slot />
            </main>
        </div>
    </div>
</template>

<script setup>
const route = useRoute()
const { logout } = useAuth()
const { me } = useMe()

const menuOpen = ref(false)
const menuRoot = ref(null)
onClickOutside(menuRoot, () => (menuOpen.value = false))

const items = computed(() => {
    const list = [
        { to: '/', label: 'All files', icon: 'folder' },
        { to: '/shared', label: 'Shared with you', icon: 'people' },
    ]
    if (me.value?.role === 'admin') {
        list.push({ to: '/users', label: 'Users', icon: 'person' })
        list.push({ to: '/tokens', label: 'API tokens', icon: 'key' })
        list.push({ to: '/logs', label: 'Activity', icon: 'history' })
    }
    return list
})
</script>