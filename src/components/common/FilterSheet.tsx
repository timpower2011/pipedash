import { MultiSelect, Select, Stack } from '@mantine/core'
import type { ReactNode } from 'react'

import { IosGroup, IosRow } from '../ios/IosList'
import { FieldRow, RowSelect } from '../ios/mobileParts'
import fieldClasses from '../ios/mobileParts.module.css'

import type { FilterSheetProps } from './filterTypes'
import { StandardModal } from './StandardModal'

const FIELD_WIDTH = '9em'

export const FilterSheet = ({
  opened,
  onClose,
  multiSelects,
  selects,
  hasActiveFilters,
  onClear,
}: FilterSheetProps): ReactNode => {
  const multiRows = multiSelects.map(({ label, data, value, onSelect, onClear }) => (
    <FieldRow key={label} title={label}>
      {(id) => (
        <MultiSelect
          id={id}
          placeholder={value.length > 0 ? undefined : 'All'}
          data={data}
          value={value}
          onOptionSubmit={(option) => onSelect(option, true)}
          onRemove={(option) => onSelect(option, false)}
          onClear={onClear}
          variant="unstyled"
          w={FIELD_WIDTH}
          classNames={{ root: fieldClasses.field, input: fieldClasses.fieldInput }}
          styles={{ pillsList: { justifyContent: 'flex-end' } }}
        />
      )}
    </FieldRow>
  ))

  const selectRows = selects.map(({ key, label, data, value, onChange, searchable }) => (
    <FieldRow key={key} title={label}>
      {(id) =>
        searchable ? (
          <Select
            id={id}
            placeholder="All"
            data={data}
            value={value}
            onChange={onChange}
            searchable
            variant="unstyled"
            w={FIELD_WIDTH}
            classNames={{ root: fieldClasses.field, input: `${fieldClasses.fieldInput} ${fieldClasses.fieldSelect}` }}
          />
        ) : (
          <RowSelect id={id} data={data} value={value ?? ''} onChange={onChange} />
        )
      }
    </FieldRow>
  ))

  const clearAndClose = (): void => {
    onClear()
    onClose()
  }

  const clearGroup = hasActiveFilters && (
    <IosGroup>
      <IosRow title="Clear filters" onClick={clearAndClose} />
    </IosGroup>
  )

  return (
    <StandardModal opened={opened} onClose={onClose} title="Filters" size="md">
      <Stack gap="lg">
        <IosGroup>
          {multiRows}
          {selectRows}
        </IosGroup>
        {clearGroup}
      </Stack>
    </StandardModal>
  )
}
