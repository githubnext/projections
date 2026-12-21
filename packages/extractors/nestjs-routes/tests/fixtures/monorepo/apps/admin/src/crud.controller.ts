import { Delete, Get, Param } from '@nestjs/common';

// Not a controller itself: the controllers that extend it inherit its handlers.
export abstract class CrudController<T extends { id: string }> {
  @Get()
  list(): T[] {
    return [];
  }

  @Get(':id')
  one(@Param('id') id: string): T | undefined {
    return undefined;
  }

  @Delete(':id')
  remove(@Param('id') id: string): void {}
}
