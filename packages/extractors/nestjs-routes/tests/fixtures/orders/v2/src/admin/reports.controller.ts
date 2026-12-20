import { Controller, Get, Header, UseGuards, UseInterceptors } from '@nestjs/common';
import { AdminGuard } from './admin.guard';
import { AuditInterceptor } from './audit.interceptor';

@Controller('reports')
@UseGuards(AdminGuard)
@UseInterceptors(AuditInterceptor)
export class ReportsController {
  @Get('daily')
  daily(): string {
    return 'daily';
  }

  @Get('export')
  @Header('Content-Type', 'text/csv')
  export(): string {
    return 'id,status\n';
  }
}
