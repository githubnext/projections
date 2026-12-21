import { Controller, Get, Param } from '@nestjs/common';
import { CrudController } from './crud.controller';
import { Auditable } from './mixins';

interface Tenant {
  id: string;
}

@Controller('tenants')
export class TenantsController extends CrudController<Tenant> {
  @Get(':id')
  one(@Param('id') id: string): Tenant {
    return { id };
  }
}

@Controller('settings')
export class SettingsController extends Auditable(CrudController) {
  @Get()
  show(): void {}
}
