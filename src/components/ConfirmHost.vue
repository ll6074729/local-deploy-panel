<script setup lang="ts">
import { useConfirmStore } from '../stores/confirm'
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from '@/components/ui/alert-dialog'
import { Button } from '@/components/ui/button'

const store = useConfirmStore()
</script>

<template>
  <AlertDialog :open="!!store.current">
    <AlertDialogContent v-if="store.current">
      <AlertDialogHeader>
        <AlertDialogTitle :class="store.current.danger ? 'text-destructive' : ''">
          {{ store.current.title }}
        </AlertDialogTitle>
        <AlertDialogDescription v-if="store.current.message">
          {{ store.current.message }}
        </AlertDialogDescription>
      </AlertDialogHeader>
      <AlertDialogFooter>
        <AlertDialogCancel as-child>
          <Button variant="outline" @click="store.cancel()">{{ store.current.cancelText || '取消' }}</Button>
        </AlertDialogCancel>
        <AlertDialogAction as-child>
          <Button :variant="store.current.danger ? 'destructive' : 'default'" @click="store.ok()">
            {{ store.current.confirmText || '确认' }}
          </Button>
        </AlertDialogAction>
      </AlertDialogFooter>
    </AlertDialogContent>
  </AlertDialog>
</template>
