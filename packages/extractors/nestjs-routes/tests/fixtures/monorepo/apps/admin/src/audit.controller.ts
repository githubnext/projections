import { Controller, Get, Version } from '@nestjs/common';
import { API_VERSION } from './versions';

@Controller('audit')
export class AuditController {
  @Get()
  @Version(API_VERSION)
  list(): void {}

  @Get('recent')
  recent(): void {}
}
