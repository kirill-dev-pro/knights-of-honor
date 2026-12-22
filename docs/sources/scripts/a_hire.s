module a_hire;

int main(CArmy *pArmy, long h)
{
  long res = 0;
  if (!pArmy) return 0;
  while (res < MSR_ARRIVED)
    res = pArmy->MoveTowardsH(this, h, pArmy->FightRange(h), 1000, (long *) 0);
  if (res != MSR_ARRIVED)  
    return 0;
  pArmy->SetStatusID(AS_HIRING);  
  while (666)
    this->Sleep(10000);
  return 0;  
};
