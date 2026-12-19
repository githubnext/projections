import { Controller, Get } from '@nestjs/common';

@Controller('daily')
export class DailyController {
  @Get()
  today(): string[] {
    return [];
  }
}
